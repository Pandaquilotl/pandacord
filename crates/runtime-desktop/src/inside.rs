//! Discord's `Discord.exe` as the launcher edited it to load Pandacord without
//! the launcher (`crates/inject/src/inside.rs`): keeps Krisp working in one, and
//! has the next build edited once Discord closes.
//!
//! Krisp loads only while `Discord.exe` carries Discord's signature, and the edit
//! breaks that. Windows checks it by mapping the file and hashing the view, so
//! views of `Discord.exe` are mapped copy-on-write here, with the one byte
//! Discord shipped put back in the private copy. Every other byte still counts
//! toward the check.

use std::{
   ffi::c_void,
   path::Path,
   process::Command,
   ptr::{
      NonNull,
      null,
      null_mut,
   },
   sync::{
      OnceLock,
      atomic::{
         AtomicPtr,
         Ordering,
      },
   },
   thread,
   time::Duration,
};

use phoenix_hook::Inline;

use crate::load_flags;

type MapViewOfFile = unsafe extern "system" fn(
   section: *mut c_void,
   access: u32,
   high: u32,
   low: u32,
   len: usize,
) -> *mut c_void;

/// `MEMORY_BASIC_INFORMATION`.
#[repr(C)]
struct Region {
   base:               *mut c_void,
   allocation:         *mut c_void,
   allocation_protect: u32,
   partition:          u16,
   size:               usize,
   state:              u32,
   protect:            u32,
   kind:               u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
   fn GetCurrentProcess() -> *mut c_void;
   fn GetModuleHandleW(name: *const u16) -> *mut c_void;
   fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
   fn K32GetMappedFileNameW(
      process: *mut c_void,
      view: *const c_void,
      name: *mut u16,
      size: u32,
   ) -> u32;
   fn UnmapViewOfFile(view: *const c_void) -> i32;
   fn VirtualQuery(address: *const c_void, region: *mut Region, len: usize) -> usize;
}

/// An edited file: its device path, and where in it which bytes belong.
struct Edited {
   name:    Vec<u16>,
   at:      u64,
   shipped: [u8; 2],
}

static EDITED: OnceLock<Edited> = OnceLock::new();
static MAP_VIEW: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Hooks file mapping when this Discord is an edited one.
pub fn install() {
   let Some((place, load_flags::EDITED)) = load_flags::running() else {
      return;
   };
   // SAFETY: a null name asks for this process's executable.
   let exe = unsafe { GetModuleHandleW(null()) };
   match hook(exe, place.file, load_flags::SHIPPED.to_le_bytes()) {
      Ok(()) => log::info!("krisp: signature checks see Discord.exe as Discord shipped it"),
      Err(err) => log::warn!("krisp: {err}, so Krisp stays off in this edited Discord"),
   }
}

/// Has views of the file mapped at `mapped` show `shipped` at `at`.
fn hook(mapped: *const c_void, at: u64, shipped: [u8; 2]) -> Result<(), String> {
   let name = mapped_name(mapped).ok_or("Windows didn't name Discord.exe's file")?;
   let _ = EDITED.set(Edited { name, at, shipped });
   let kernelbase: Vec<u16> = "kernelbase.dll\0".encode_utf16().collect();
   // SAFETY: a NUL-terminated name; kernelbase is loaded in every process.
   let module = unsafe { GetModuleHandleW(kernelbase.as_ptr()) };
   // SAFETY: a live module and a NUL-terminated name.
   let target = NonNull::new(unsafe { GetProcAddress(module, c"MapViewOfFile".as_ptr().cast()) })
      .ok_or("no MapViewOfFile in kernelbase")?;
   let detour = NonNull::new((map_view as *const ()).cast_mut().cast()).ok_or("no detour")?;
   // SAFETY: the detour has MapViewOfFile's signature and reads the original
   // from the slot sunhook fills first.
   unsafe { Inline::attach_into(target, detour, &MAP_VIEW) }
      .map(|_| ())
      .map_err(|err| err.to_string())
}

unsafe extern "system" fn map_view(
   section: *mut c_void,
   access: u32,
   high: u32,
   low: u32,
   len: usize,
) -> *mut c_void {
   const FILE_MAP_COPY: u32 = 0x1;
   const FILE_MAP_READ: u32 = 0x4;

   // SAFETY: sunhook stores the original before the jump goes in.
   let original = unsafe {
      std::mem::transmute::<*mut c_void, MapViewOfFile>(MAP_VIEW.load(Ordering::Acquire))
   };
   // SAFETY: the caller's arguments.
   let view = unsafe { original(section, access, high, low, len) };
   if view.is_null() || access != FILE_MAP_READ {
      return view;
   }
   let start = u64::from(high) << 32 | u64::from(low);
   let Some((edited, within)) = EDITED.get().and_then(|edited| {
      let within = usize::try_from(edited.at.checked_sub(start)?).ok()?;
      let inside = within.checked_add(edited.shipped.len())? <= data_len(view)?;
      (inside && mapped_name(view)? == edited.name).then_some((edited, within))
   }) else {
      return view;
   };
   // SAFETY: the caller's section and range. One that can be read can be
   // mapped copy-on-write.
   let copy = unsafe { original(section, FILE_MAP_COPY, high, low, len) };
   if copy.is_null() {
      return view;
   }
   // SAFETY: `within` and the bytes after it lie in the view, which maps the
   // same range as the one measured and is writable. The first view was never
   // handed out.
   unsafe {
      copy
         .cast::<u8>()
         .add(within)
         .cast::<[u8; 2]>()
         .write_unaligned(edited.shipped);
      UnmapViewOfFile(view);
   }
   copy
}

/// The length of the view of a file's bytes at `view`, `None` for one mapped
/// as a program, whose offsets aren't the file's.
fn data_len(view: *const c_void) -> Option<usize> {
   const MEM_MAPPED: u32 = 0x4_0000;

   let mut region = std::mem::MaybeUninit::<Region>::zeroed();
   // SAFETY: `region` holds the length passed.
   let filled = unsafe { VirtualQuery(view, region.as_mut_ptr(), size_of::<Region>()) };
   // SAFETY: every field of a zeroed `Region` is valid.
   let region = unsafe { region.assume_init() };
   (filled != 0 && region.kind == MEM_MAPPED).then_some(region.size)
}

/// The device path of the file mapped at `view`.
fn mapped_name(view: *const c_void) -> Option<Vec<u16>> {
   let mut name = vec![0u16; 1024];
   // SAFETY: `name` holds the 1024 units passed.
   let len = unsafe { K32GetMappedFileNameW(GetCurrentProcess(), view, name.as_mut_ptr(), 1024) };
   name.truncate(len as usize);
   (!name.is_empty()).then_some(name)
}

/// Waits for Discord's updater to unpack a newer build beside this one, then
/// leaves the launcher waiting for Discord to close, which is when that build
/// can be edited. Restarts from inside Discord go through the launcher, which
/// edits it on the way, so this is for a Discord started directly next.
pub fn watch() {
   const POLL: Duration = Duration::from_secs(30);

   let Some(build) = std::env::current_exe()
      .ok()
      .and_then(|exe| exe.parent().map(Path::to_path_buf))
   else {
      return;
   };
   // Outside Discord's own install only the launcher brings builds.
   let (Some(root), Some(running)) = (
      crate::channel::root(&build).map(Path::to_path_buf),
      version_of(&build),
   ) else {
      return;
   };
   let Some(launcher) = phoenix_ui_desktop::launcher() else {
      return;
   };
   let _ = thread::Builder::new()
      .name("pandacord-builds".to_owned())
      .spawn(move || {
         while !(launcher.with_file_name("inside-discord").is_file()
            && has_newer(&root, &running))
         {
            thread::sleep(POLL);
         }
         match Command::new(&launcher)
            .arg("--edit-discord")
            .arg(std::process::id().to_string())
            .spawn()
         {
            Ok(_) => log::info!("a newer Discord loads Pandacord once this one closes"),
            Err(err) => log::warn!("{}: {err}", launcher.display()),
         }
      });
}

fn version_of(build: &Path) -> Option<Vec<u32>> {
   crate::channel::build_version(build.file_name()?.to_str()?)
}

fn has_newer(root: &Path, running: &[u32]) -> bool {
   std::fs::read_dir(root).is_ok_and(|entries| {
      entries
         .flatten()
         .any(|entry| version_of(&entry.path()).is_some_and(|version| *version > *running))
   })
}

#[cfg(test)]
mod tests {
   use std::{
      fs,
      os::windows::ffi::OsStrExt as _,
      path::PathBuf,
   };

   use super::*;

   #[repr(C)]
   struct FileInfo {
      size:    u32,
      path:    *const u16,
      file:    *mut c_void,
      subject: *const c_void,
   }

   /// `WINTRUST_DATA`.
   #[repr(C)]
   struct TrustData {
      size:       u32,
      policy:     *mut c_void,
      sip:        *mut c_void,
      ui:         u32,
      revocation: u32,
      choice:     u32,
      file:       *const FileInfo,
      action:     u32,
      state:      *mut c_void,
      url:        *mut u16,
      flags:      u32,
      context:    u32,
      signature:  *mut c_void,
   }

   #[link(name = "wintrust")]
   unsafe extern "system" {
      fn WinVerifyTrust(window: *mut c_void, action: *const [u32; 4], data: *mut TrustData) -> i32;
   }

   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
   }

   fn wide(path: &Path) -> Vec<u16> {
      path.as_os_str().encode_wide().chain([0]).collect()
   }

   /// What Discord's own check of `exe` starts with, 0 for a good signature.
   fn signature(exe: &Path) -> i32 {
      /// `WINTRUST_ACTION_GENERIC_VERIFY_V2`.
      static ACTION: [u32; 4] = [0x00AA_C56B, 0x11D0_CD44, 0xC000_C28C, 0xEE95_C24F];
      let path = wide(exe);
      let file = FileInfo {
         size:    size_of::<FileInfo>().try_into().unwrap(),
         path:    path.as_ptr(),
         file:    null_mut(),
         subject: null(),
      };
      let mut data = TrustData {
         size:       size_of::<TrustData>().try_into().unwrap(),
         policy:     null_mut(),
         sip:        null_mut(),
         ui:         2,
         revocation: 0,
         choice:     1,
         file:       &raw const file,
         action:     0,
         state:      null_mut(),
         url:        null_mut(),
         flags:      0x1000,
         context:    0,
         signature:  null_mut(),
      };
      // SAFETY: a file check with no window, whose structures outlive the call.
      unsafe { WinVerifyTrust(null_mut(), &raw const ACTION, &raw mut data) }
   }

   /// A program with a signature of its own, which Edge is on every PC and the
   /// others on GitHub's.
   fn signed() -> Option<PathBuf> {
      [
         r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
         r"C:\Program Files\PowerShell\7\pwsh.exe",
         r"C:\Program Files\Google\Chrome\Application\chrome.exe",
      ]
      .into_iter()
      .map(PathBuf::from)
      .find(|exe| exe.is_file() && signature(exe) == 0)
   }

   #[test]
   fn an_edited_program_still_checks_as_signed() {
      const AS_DATA: u32 = 0x2;
      // Inside the DOS stub's text, which the signature covers.
      const AT: usize = 0x50;
      const BAD_DIGEST: i32 = 0x8009_6010_u32.cast_signed();
      let Some(original) = signed() else {
         println!("no signed program here, so nothing was checked");
         return;
      };
      let dir = std::env::temp_dir().join(format!("pandacord-signed-{}", std::process::id()));
      fs::create_dir_all(&dir).unwrap();
      let exe = dir.join("edited.exe");
      let mut bytes = fs::read(&original).unwrap();
      let shipped = [bytes[AT], bytes[AT + 1]];
      bytes[AT] ^= 0xFF;
      fs::write(&exe, &bytes).unwrap();
      assert_eq!(signature(&exe), BAD_DIGEST);

      // SAFETY: a NUL-terminated path, mapped as data. The low bits mark that.
      let module = unsafe { LoadLibraryExW(wide(&exe).as_ptr(), null_mut(), AS_DATA) };
      assert!(!module.is_null());
      hook(module.map_addr(|addr| addr & !3), AT as u64, shipped).unwrap();
      assert_eq!(signature(&exe), 0);

      // Any other change still shows, as does the same one elsewhere.
      let other = dir.join("other.exe");
      fs::write(&other, &bytes).unwrap();
      assert_eq!(signature(&other), BAD_DIGEST);
      assert_eq!(fs::read(&exe).unwrap(), bytes);
      let _ = fs::remove_dir_all(&dir);
   }

   #[test]
   fn sees_a_newer_build_only() {
      let root = std::env::temp_dir().join(format!("pandacord-newer-{}", std::process::id()));
      let _ = fs::remove_dir_all(&root);
      for build in ["phoenix-2.0.101321", "phoenix-2.0.101989", "phoenix-2.0.102000.partial", "app-9.0.0"] {
         fs::create_dir_all(root.join(build)).unwrap();
      }
      assert!(!has_newer(&root, &[2, 0, 101_989]));
      assert!(has_newer(&root, &[2, 0, 101_321]));
      fs::remove_dir_all(&root).unwrap();
   }
}
