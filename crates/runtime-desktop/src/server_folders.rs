//! The server list's folders, for `phoenix.ui.onServerFolders` and
//! `phoenix.ui.setServerFolder`.
//!
//! `server_list`'s detour on the list's render calls [`before_render`] with
//! Discord's live `Rail`. Changes plugins asked for run there the way
//! Discord's own "collapse all" does them, by saving the setting and filling
//! the list's copy from it, and what the list then holds goes to plugins.

use std::{
   ffi::c_void,
   panic::{
      self,
      AssertUnwindSafe,
   },
   sync::{
      Mutex,
      OnceLock,
      PoisonError,
      atomic::{
         AtomicBool,
         AtomicU8,
         Ordering,
      },
      mpsc,
   },
};

use phoenix_sigs::locate::rail::Folders;

use crate::{
   js,
   server_list,
};

/// What the list shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
   /// The open folders' ids, ascending.
   pub open:  Vec<u64>,
   /// The server on screen.
   pub guild: Option<u64>,
}

type GlobalFn = unsafe extern "C" fn(*mut c_void) -> *const c_void;
type StoreFn = unsafe extern "C" fn(*const c_void) -> *const c_void;
type SetFn = unsafe extern "C" fn(*const c_void, u64, bool);
type SyncFn = unsafe extern "C" fn(*mut u8, *mut c_void);

struct Found {
   folders: Folders,
   global:  GlobalFn,
   store:   StoreFn,
   set:     SetFn,
   sync:    SyncFn,
}

/// More open folders than this means the set was misread.
const MAX_BUCKETS: usize = 1 << 12;

static FOUND: OnceLock<Found> = OnceLock::new();
/// Folders to open or close at the next render, in order.
static CHANGES: Mutex<Vec<(u64, bool)>> = Mutex::new(Vec::new());
/// Read before every render.
static PENDING: AtomicBool = AtomicBool::new(false);
/// The [`Listener`]s that listen, a bit each.
static WATCHED: AtomicU8 = AtomicU8::new(0);
static LAST: Mutex<Option<State>> = Mutex::new(None);

pub fn install(ix: &crate::located::LazyIndex<'_>) {
   let folders = match crate::located::RAIL_FOLDERS.get(ix) {
      Ok(folders) => folders,
      Err(err) => {
         log::warn!("server folders: {err}, plugins cannot open or close them");
         return;
      },
   };
   // SAFETY: the locator found functions of these signatures there, and their
   // arguments are all words, which Rust's ABI passes as C's does.
   let found = unsafe {
      Found {
         folders,
         global: std::mem::transmute::<usize, GlobalFn>(folders.global),
         store: std::mem::transmute::<usize, StoreFn>(folders.store),
         set: std::mem::transmute::<usize, SetFn>(folders.set),
         sync: std::mem::transmute::<usize, SyncFn>(folders.sync),
      }
   };
   let _ = FOUND.set(found);
   log::info!("server folders: found the setter @ {:#x}", folders.set);
}

/// Whether folders can be read and set, which takes the list's render too.
pub fn ready() -> bool {
   FOUND.get().is_some() && server_list::ready()
}

/// Opens or closes `folder` when the list next draws, which this asks for.
pub fn set(folder: u64, open: bool) {
   let mut changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
   changes.retain(|&(id, _)| id != folder);
   changes.push((folder, open));
   PENDING.store(true, Ordering::Release);
   drop(changes);
   server_list::invalidate();
}

/// The plugins of one engine.
#[derive(Clone, Copy)]
pub enum Listener {
   Js   = 1,
   Wasm = 2,
}

/// Starts or stops reading the list for `listener`. Starting forgets the last
/// state, so a new listener hears the current one.
pub fn watch(listener: Listener, on: bool) {
   if on {
      WATCHED.fetch_or(listener as u8, Ordering::AcqRel);
   } else {
      WATCHED.fetch_and(!(listener as u8), Ordering::AcqRel);
   }
   if on {
      *LAST.lock().unwrap_or_else(PoisonError::into_inner) = None;
      server_list::invalidate();
   }
}

/// Runs what plugins asked for and tells them what changed.
///
/// # Safety
///
/// `rail` and `cx` are the arguments of a call to the list's render, on GPUI's
/// UI thread.
pub unsafe fn before_render(rail: *mut u8, cx: *mut c_void) {
   let Some(found) = FOUND.get() else {
      return;
   };
   if PENDING.swap(false, Ordering::AcqRel) {
      let changes = std::mem::take(&mut *CHANGES.lock().unwrap_or_else(PoisonError::into_inner));
      // SAFETY: forwarded from the caller. The render has drawn nothing yet,
      // so this is the order a press on a folder leaves: saved, then filled,
      // then drawn.
      unsafe {
         let store = (found.store)((found.global)(cx));
         for (folder, open) in changes {
            (found.set)(store, folder, open);
         }
         (found.sync)(rail, cx);
      }
   }
   if WATCHED.load(Ordering::Acquire) != 0 {
      let _ = panic::catch_unwind(AssertUnwindSafe(|| {
         // SAFETY: forwarded from the caller.
         if let Some(state) = unsafe { read(&found.folders, rail) } {
            publish(state);
         }
      }));
   }
}

/// # Safety
///
/// `rail` is Discord's live `Rail`.
unsafe fn read(folders: &Folders, rail: *const u8) -> Option<State> {
   // SAFETY: the located fields sit in the live `Rail`, an `Option<u64>` as a
   // tag word and its value.
   let guild = unsafe {
      let [tag, id] = rail
         .offset(folders.selected)
         .cast::<[u64; 2]>()
         .read_unaligned();
      (tag == 1).then_some(id)
   };
   // SAFETY: a `HashSet<u64, _>` starts with its table there.
   let open = unsafe { ids(rail.offset(folders.expanded).cast()) }?;
   Some(State { open, guild })
}

/// The ids in a hashbrown table: its control bytes, its bucket mask, the
/// inserts it has left and its count, a word each. Entry `i` sits `i + 1` words
/// before the control bytes, and is filled when control byte `i` is below 0x80.
///
/// # Safety
///
/// `table` is a live `RawTable<u64>`.
unsafe fn ids(table: *const usize) -> Option<Vec<u64>> {
   // SAFETY: forwarded from the caller.
   let [ctrl, mask, _, count] = unsafe { table.cast::<[usize; 4]>().read_unaligned() };
   if count == 0 {
      return Some(Vec::new());
   }
   let buckets = mask.checked_add(1)?;
   if ctrl == 0
      || !ctrl.is_multiple_of(align_of::<u64>())
      || !buckets.is_power_of_two()
      || buckets > MAX_BUCKETS
      || count >= buckets
   {
      return None;
   }
   let entries = std::ptr::with_exposed_provenance::<u64>(ctrl);
   let ctrl = entries.cast::<u8>();
   let mut found = (0..buckets)
      // SAFETY: a table has one control byte for each bucket.
      .filter(|&at| unsafe { ctrl.add(at).read() } < 0x80)
      // SAFETY: bucket `at` is filled, so its entry is there.
      .map(|at| unsafe { entries.sub(at + 1).read() })
      .collect::<Vec<_>>();
   if found.len() != count {
      return None;
   }
   found.sort_unstable();
   Some(found)
}

/// The open folders of the list `rail`.
///
/// # Safety
///
/// `rail` is Discord's live `Rail`.
#[cfg(all(windows, x86_desktop))]
pub unsafe fn open(rail: *mut u8) -> Vec<u64> {
   table(rail)
      // SAFETY: forwarded from the caller.
      .and_then(|table| unsafe { ids(table.cast()) })
      .unwrap_or_default()
}

/// Where the list `rail` keeps its set of open folders: the words [`ids`]
/// reads.
#[cfg(all(windows, x86_desktop))]
pub fn table(rail: *mut u8) -> Option<*mut [usize; 4]> {
   let found = FOUND.get()?;
   Some(rail.wrapping_offset(found.folders.expanded).cast())
}

fn publish(state: State) {
   let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
   if last.as_ref() == Some(&state) {
      return;
   }
   *last = Some(state.clone());
   drop(last);
   if let Some(tx) = worker() {
      let _ = tx.send(state);
   }
}

/// The thread that runs plugins' handlers, kept only once it started.
fn worker() -> Option<&'static mpsc::Sender<State>> {
   static WORKER: OnceLock<mpsc::Sender<State>> = OnceLock::new();
   if let Some(tx) = WORKER.get() {
      return Some(tx);
   }
   // Only the UI thread gets here, so there is no race to start it.
   let (tx, rx) = mpsc::channel::<State>();
   let spawned = std::thread::Builder::new()
      .name("pandacord-server-folders".to_owned())
      .spawn(move || {
         while let Ok(state) = rx.recv() {
            if let Some(engine) = phoenix_runtime::engine() {
               js::ui::server_folders_changed(&engine, &state);
            }
            phoenix_runtime::wasm_server_folders(&state.open, state.guild);
         }
      });
   match spawned {
      Ok(_) => Some(WORKER.get_or_init(|| tx)),
      Err(err) => {
         log::warn!("server folders: no thread for plugins' handlers: {err}");
         None
      },
   }
}

#[cfg(test)]
mod tests {
   use super::ids;

   /// A table of 8 buckets with `filled` entries, as hashbrown lays one out.
   fn table(filled: &[(usize, u64)], count: usize) -> Option<Vec<u64>> {
      #[repr(C, align(8))]
      struct Table {
         entries: [u64; 8],
         ctrl:    [u8; 24],
      }
      let mut memory = Table {
         entries: [0xDEAD; 8],
         ctrl:    [0xFF; 24],
      };
      for &(at, id) in filled {
         memory.entries[7 - at] = id;
         memory.ctrl[at] = 0x11;
      }
      let ctrl = (&raw const memory).cast::<u8>().wrapping_add(64);
      let head = [ctrl.expose_provenance(), 7, 0, count];
      // SAFETY: `head` describes `memory`, which outlives the call.
      unsafe { ids(head.as_ptr()) }
   }

   #[test]
   fn reads_filled_buckets() {
      assert_eq!(
         table(&[(0, 30), (5, 10), (7, 20)], 3),
         Some(vec![10, 20, 30])
      );
   }

   #[test]
   fn empty_table_is_never_followed() {
      let head = [8_usize, 0, 0, 0];
      // SAFETY: an empty table's pointers are not read.
      assert_eq!(unsafe { ids(head.as_ptr()) }, Some(Vec::new()));
   }

   #[test]
   fn refuses_a_count_the_control_bytes_do_not_match() {
      assert_eq!(table(&[(1, 10)], 2), None);
   }
}
