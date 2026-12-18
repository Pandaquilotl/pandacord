//! A second column beside the server list with the open folders' servers, for
//! `phoenix.ui.showFolderSidebar`.
//!
//! Discord draws a folder and, when it is open, the servers in it as one entry
//! of the list. So the column holds the open folders' entries, drawn by
//! Discord's own function with their clicks, badges and menus, and while one is
//! there, the list draws that folder as closed. What the list says is open
//! never changes, so a press on either copy closes the folder.
//!
//! The list's entries are only known by their index, so each folder's is noted
//! when the list draws it, and an open folder stays in the list until then.
//!
//! The column sits inside the list's own element, and what lays out the rest of
//! the window beside the list is told it is wide enough for both.

use std::{
   cell::{
      Cell,
      RefCell,
   },
   ffi::c_void,
   mem::MaybeUninit,
   ptr,
   sync::{
      Mutex,
      OnceLock,
      PoisonError,
      atomic::{
         AtomicBool,
         AtomicUsize,
         Ordering,
      },
   },
};

use phoenix_hook::image::Image;
use phoenix_sigs::locate::rail::FolderRow;

use crate::{
   gpui::{
      self,
      RawAnyElement,
      RawDiv,
      gpui_px,
      zoomed,
   },
   modal,
   server_folders,
   server_list::{
      self,
      ItemFn,
   },
};

/// `fn(out, &Rail, index, row: Row, u32, bool, window, cx) -> out`, which draws
/// a server or a folder of the list. It takes the row over.
type RowFn = unsafe extern "C" fn(
   *mut RawAnyElement,
   *mut u8,
   usize,
   *const u8,
   usize,
   usize,
   usize,
   usize,
) -> *mut RawAnyElement;
/// `fn(out, id, open: bool, window, cx, caller) -> out`, how far a folder is
/// open.
type SlideFn =
   unsafe extern "C" fn(*mut c_void, *mut u8, usize, usize, usize, usize) -> *mut c_void;
/// `fn(out, window, cx, folder: &u64, &progress) -> out`, or from build 101652
/// `fn(out, id: u32, id: u32, window, folder: &u64, &progress) -> out`. The
/// detour takes the most and passes them all on, which a function that takes
/// fewer ignores.
type PublishFn =
   unsafe extern "C" fn(*mut c_void, usize, usize, usize, usize, usize) -> *mut c_void;
/// `fn(window, cx, &[&settled, folder: &u64, &open])`, or from build 101652
/// `fn(id: u32, id: u32, window, &[..])`, taken the same way.
type SettleFn = unsafe extern "C" fn(usize, usize, usize, usize, usize, usize);
/// `f32 rail()`, the server list's width.
type WidthFn = unsafe extern "C" fn() -> f32;

const OVERFLOW_SCROLL: u8 = 3;
/// `Position::Absolute`.
const POSITION_ABSOLUTE: u8 = 1;
/// Space under the last server, so the user panel over the bottom of the
/// column hides none once it is scrolled there.
const END_PX: f32 = 88.0;
/// What an empty hashbrown table's control bytes point at.
static EMPTY: EmptyGroup = EmptyGroup([0xFF; 32]);

#[repr(align(16))]
struct EmptyGroup([u8; 32]);

static ROW: OnceLock<(RowFn, FolderRow)> = OnceLock::new();
static SLIDE: OnceLock<SlideFn> = OnceLock::new();
static PUBLISH: OnceLock<PublishFn> = OnceLock::new();
static SETTLE: OnceLock<SettleFn> = OnceLock::new();
/// Which of publish's arguments, `out` first, is the folder
/// ([`FolderRow::folder`]). Settle's state is the one before it.
static FOLDER: AtomicUsize = AtomicUsize::new(0);
static WIDTH: OnceLock<WidthFn> = OnceLock::new();
/// Plugins that want the column.
static HOLDERS: Mutex<usize> = Mutex::new(0);
static WANTED: AtomicBool = AtomicBool::new(false);
/// Whether the column was drawn last, so the list is twice as wide.
static WIDE: AtomicBool = AtomicBool::new(false);

/// A folder's entry, as the list last drew it.
#[derive(Clone, Copy)]
struct Entry {
   folder: u64,
   index:  usize,
   /// The two arguments after the index.
   args:   [usize; 2],
}

thread_local! {
   /// Drawing a folder of the column as closed for the list.
   static CLOSED: Cell<bool> = const { Cell::new(false) };
   /// The entry being drawn for the list.
   static DRAWING: Cell<Option<(usize, [usize; 2])>> = const { Cell::new(None) };
   /// The folder the column is drawing, and whether it was that one.
   static COLUMN: Cell<Option<(u64, bool)>> = const { Cell::new(None) };
   static ENTRIES: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
   /// The folders in the column, which the list draws as closed.
   static SHOWN: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

pub fn install(image: &Image<'static>, ix: &crate::located::LazyIndex<'_>) {
   let found = crate::located::RAIL_FOLDER_ROW
      .get(ix)
      .and_then(|row| Ok((row, crate::located::RAIL_WIDTHS.get(ix)?)));
   let (row, widths) = match found {
      Ok(found) => found,
      Err(err) => {
         log::warn!("folder sidebar: {err}, no second column");
         return;
      },
   };
   // SAFETY: the locator found `f32 rail()` there.
   let _ = WIDTH.set(unsafe { std::mem::transmute::<usize, WidthFn>(widths.rail) });
   // SAFETY: runs from `prepare` before Discord's threads, and `slide` has the
   // function's ABI, its return slot first.
   let Some(original) = (unsafe {
      crate::hook_sret::<SlideFn>(
         image,
         row.slide,
         slide as *const () as usize,
         "folder sidebar animation",
      )
   }) else {
      return;
   };
   let _ = SLIDE.set(original);
   FOLDER.store(row.folder, Ordering::Release);
   // Each original is kept before the next hook, which may fail: a detour whose
   // original is missing would wait for it forever.
   // SAFETY: as above, with the function's own ABI.
   let Some(original) = (unsafe {
      crate::hook_sret::<PublishFn>(
         image,
         row.publish,
         publish as *const () as usize,
         "folder sidebar progress",
      )
   }) else {
      return;
   };
   let _ = PUBLISH.set(original);
   // SAFETY: as above.
   let Some(original) = (unsafe {
      crate::hook::<SettleFn>(
         image,
         row.settle,
         settle as *const () as usize,
         "folder sidebar state",
      )
   }) else {
      return;
   };
   let _ = SETTLE.set(original);
   for site in widths.sites {
      // SAFETY: runs before Discord's threads; the detour has the width's
      // signature.
      if let Err(err) = unsafe { image.hook_call(site, &[], wide as *const () as usize) } {
         log::warn!("folder sidebar: width call @ {site:#x}: {err}, no second column");
         return;
      }
   }
   // SAFETY: as above, with the row renderer's ABI.
   if let Some(original) = unsafe {
      crate::hook_sret::<RowFn>(
         image,
         row.draw,
         row_detour as *const () as usize,
         "folder sidebar rows",
      )
   } {
      let _ = ROW.set((original, row));
      log::info!("folder sidebar: hooked the folders @ {:#x}", row.draw);
   }
}

pub fn ready() -> bool {
   ROW.get().is_some() && server_folders::ready() && modal::supports_div_id()
}

/// Holds the column shown until the matching `show(false)`. False where it
/// can't be drawn.
pub fn show(hold: bool) -> bool {
   if !ready() {
      return false;
   }
   let mut holders = HOLDERS.lock().unwrap_or_else(PoisonError::into_inner);
   *holders = if hold {
      *holders + 1
   } else {
      holders.saturating_sub(1)
   };
   WANTED.store(*holders > 0, Ordering::Release);
   drop(holders);
   crate::accessories::invalidate_discord_windows();
   true
}

/// The server list's own width.
fn list_width() -> f32 {
   // SAFETY: it reads only Discord's density setting.
   WIDTH.get().map_or(0.0, |width| unsafe { width() })
}

/// How much wider the column makes the list.
pub fn extra() -> f32 {
   if WIDE.load(Ordering::Acquire) {
      list_width()
   } else {
      0.0
   }
}

/// What the layout beside the list reads as its width.
extern "C" fn wide() -> f32 {
   list_width() + extra()
}

/// Keeps how far a folder is open apart for the list's closed one, which would
/// otherwise start the column's over in every frame.
extern "C" fn slide(
   out: *mut c_void,
   id: *mut u8,
   open: usize,
   window: usize,
   cx: usize,
   caller: usize,
) -> *mut c_void {
   let original = *SLIDE.wait();
   if CLOSED.get()
      && let Some((_, layout)) = ROW.get()
      // SAFETY: `id` is the caller's `ElementId`, handed over by address.
      && unsafe { id.read() } == layout.tag
   {
      // SAFETY: that tag's id keeps an integer there, made from the folder's.
      unsafe {
         let key = id.add(layout.key);
         key.write(!key.read());
      }
   }
   // SAFETY: the original runs with Discord's own arguments.
   unsafe { original(out, id, open, window, cx, caller) }
}

/// Tells a folder's servers how far it is open. They are only in the column, so
/// what the list's closed one says goes to a folder that does not exist.
extern "C" fn publish(
   out: *mut c_void,
   a: usize,
   b: usize,
   c: usize,
   d: usize,
   e: usize,
) -> *mut c_void {
   let original = *PUBLISH.wait();
   let mut args = [a, b, c, d, e];
   // The folder's place among the arguments after `out`.
   let at = FOLDER.load(Ordering::Acquire).wrapping_sub(1);
   if !CLOSED.get() || at >= args.len() {
      // SAFETY: the original runs with Discord's own arguments.
      return unsafe { original(out, a, b, c, d, e) };
   }
   // SAFETY: that argument is the caller's folder id, by reference.
   let nobody = !unsafe { ptr::with_exposed_provenance::<u64>(args[at]).read() };
   args[at] = (&raw const nobody).expose_provenance();
   let [a, b, c, d, e] = args;
   // SAFETY: as above; the id is only read during the call.
   unsafe { original(out, a, b, c, d, e) }
}

/// [`publish`], for whether the folder is done opening or closing.
extern "C" fn settle(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) {
   let original = *SETTLE.wait();
   let mut args = [a, b, c, d, e, f];
   // The state's place: publish's arguments without `out`, one before the
   // folder.
   let at = FOLDER.load(Ordering::Acquire).wrapping_sub(1);
   if !CLOSED.get() || at >= args.len() {
      // SAFETY: the original runs with Discord's own arguments.
      return unsafe { original(a, b, c, d, e, f) };
   }
   // SAFETY: the caller's three references, the second to its folder id.
   let [settled, folder, open] =
      unsafe { ptr::with_exposed_provenance::<[usize; 3]>(args[at]).read() };
   // SAFETY: as above.
   let nobody = !unsafe { ptr::with_exposed_provenance::<u64>(folder).read() };
   let state = [settled, (&raw const nobody).expose_provenance(), open];
   args[at] = (&raw const state).expose_provenance();
   let [a, b, c, d, e, f] = args;
   // SAFETY: as above; the references are only read during the call.
   unsafe { original(a, b, c, d, e, f) };
}

/// Runs `draw`, which draws the list's entry `index`.
pub fn entry<T>(index: usize, args: [usize; 2], draw: impl FnOnce() -> T) -> T {
   if COLUMN.get().is_some() {
      return draw();
   }
   let outer = DRAWING.replace(Some((index, args)));
   let drawn = draw();
   DRAWING.set(outer);
   drawn
}

/// The column for the list about to render, and whether the folders in it
/// changed, so the list must measure its entries again.
///
/// # Safety
///
/// The arguments are those of a call to the list's render, on GPUI's UI
/// thread, and `item` is the original that draws an entry.
pub unsafe fn column(
   item: ItemFn,
   rail: *mut u8,
   window: *mut c_void,
   cx: *mut c_void,
) -> (Option<RawDiv>, bool) {
   let open = if WANTED.load(Ordering::Acquire) {
      // SAFETY: forwarded from the caller.
      unsafe { server_folders::open(rail) }
   } else {
      Vec::new()
   };
   let entries = ENTRIES.with_borrow(|entries| {
      entries
         .iter()
         .filter(|entry| open.contains(&entry.folder))
         .copied()
         .collect::<Vec<_>>()
   });
   let mut shown = Vec::new();
   let mut drawn = Vec::new();
   for entry in entries {
      let mut out = MaybeUninit::<RawAnyElement>::uninit();
      COLUMN.set(Some((entry.folder, false)));
      // SAFETY: Discord's own call for this entry, whose fourth argument is an
      // `Option` of a box its other caller leaves out too. The render has the
      // same context.
      unsafe {
         item(
            out.as_mut_ptr(),
            rail,
            entry.index,
            entry.args[0],
            entry.args[1],
            0,
            window as usize,
            cx as usize,
         );
      }
      if COLUMN.take().is_some_and(|(_, found)| found) {
         shown.push(entry.folder);
         // SAFETY: the call above wrote the element.
         drawn.push(unsafe { out.assume_init() });
      } else {
         // The list was rearranged: that entry is another's now. Its element
         // lives in the frame's arena, which frees it.
         ENTRIES.with_borrow_mut(|entries| entries.retain(|it| it.folder != entry.folder));
      }
   }
   let changed = SHOWN.with_borrow_mut(|last| {
      let changed = *last != shown;
      *last = shown;
      changed
   });
   let column = if drawn.is_empty() { None } else { build(drawn) };
   if WIDE.swap(column.is_some(), Ordering::AcqRel) != column.is_some() {
      // What is around the list was laid out with its old width.
      crate::accessories::invalidate_discord_windows();
   }
   if column.is_none() {
      SHOWN.with_borrow_mut(Vec::clear);
   }
   (column, changed)
}

fn build(drawn: Vec<RawAnyElement>) -> Option<RawDiv> {
   let mut column = gpui::v_stack(0.0)?;
   if !modal::set_div_id(&mut column, "pandacord-folder-sidebar") {
      return None;
   }
   gpui::style_div(&mut column, |s| {
      s.set(s.at.position, POSITION_ABSOLUTE);
      s.lengths(&s.at.inset, gpui_px(0.0));
      s.length(s.at.padding[2], zoomed(END_PX));
      s.set(s.at.overflow_y, OVERFLOW_SCROLL);
   });
   for mut element in drawn {
      if !gpui::push_any(&mut column, &mut element) {
         return None;
      }
   }
   // The column takes its height from this, not from the servers in it, so it
   // has something to scroll.
   let mut frame = gpui::raw_div()?;
   gpui::style_div(&mut frame, |s| {
      s.length(s.at.size[0], zoomed(list_width()));
      s.length(s.at.size[1], gpui::W_FULL);
      s.float(s.at.flex_shrink, 0.0);
   });
   Some(gpui::push_div(frame, column))
}

/// Puts `column` beside the list, whose element `out` holds.
///
/// # Safety
///
/// `out` holds the `Div` the list's render wrote.
pub unsafe fn attach(out: *mut u8, column: RawDiv) {
   let (Some(size), Some(mut row)) = (
      gpui::layout().map(|layout| layout.div.size),
      gpui::h_row(0.0, false),
   ) else {
      return;
   };
   let mut list = RawDiv::zeroed();
   // SAFETY: moves the list's `Div` out of `out`, which gets the row below.
   unsafe { ptr::copy_nonoverlapping(out, list.as_mut_ptr(), size) };
   gpui::style_div(&mut list, |s| {
      s.length(s.at.size[0], zoomed(list_width()));
      s.float(s.at.flex_shrink, 0.0);
   });
   gpui::style_div(&mut row, |s| {
      s.lengths(&s.at.size, gpui::W_FULL);
   });
   let row = gpui::push_div(gpui::push_div(row, list), column);
   // SAFETY: `out` has room for a `Div`, and its own was moved out above.
   unsafe { ptr::copy_nonoverlapping(row.as_ptr(), out, size) };
}

extern "C" fn row_detour(
   out: *mut RawAnyElement,
   rail: *mut u8,
   index: usize,
   row: *const u8,
   a4: usize,
   a5: usize,
   a6: usize,
   a7: usize,
) -> *mut RawAnyElement {
   let (original, layout) = *ROW.wait();
   // SAFETY: the original runs with Discord's own arguments.
   let draw = || unsafe { original(out, rail, index, row, a4, a5, a6, a7) };
   if !WANTED.load(Ordering::Acquire) || row.is_null() {
      return draw();
   }
   // SAFETY: a live row, whose first word tells a folder from a server, and
   // whose folder id the locator found at `layout.id`.
   let folder = unsafe {
      (row.cast::<usize>().read_unaligned() != usize::MAX)
         .then(|| row.offset(layout.id).cast::<u64>().read_unaligned())
   };
   if let Some((wanted, _)) = COLUMN.get() {
      COLUMN.set(Some((wanted, folder == Some(wanted))));
      return draw();
   }
   let Some(folder) = folder else {
      return draw();
   };
   if let Some((index, args)) = DRAWING.get() {
      note(Entry {
         folder,
         index,
         args,
      });
   }
   if !SHOWN.with_borrow(|shown| shown.contains(&folder)) {
      return draw();
   }
   let Some(table) = server_folders::table(rail) else {
      return draw();
   };
   // SAFETY: the list's set of open folders, only read on this thread, is
   // empty while the folder is drawn and whole again right after. The words
   // replaced are those of hashbrown's own empty table.
   unsafe {
      let open = table.read_unaligned();
      table.write_unaligned([(&raw const EMPTY.0).expose_provenance(), 0, 0, 0]);
      CLOSED.set(true);
      let drawn = draw();
      CLOSED.set(false);
      table.write_unaligned(open);
      drawn
   }
}

/// Notes where the list drew a folder. An open one not yet in the column goes
/// there at the next render.
fn note(entry: Entry) {
   let moved = ENTRIES.with_borrow_mut(|entries| {
      if let Some(known) = entries.iter_mut().find(|it| it.folder == entry.folder) {
         let moved = known.index != entry.index;
         *known = entry;
         moved
      } else {
         entries.push(entry);
         entries.sort_unstable_by_key(|entry| entry.index);
         true
      }
   });
   if moved {
      server_list::invalidate();
   }
}
