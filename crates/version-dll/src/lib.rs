//! The `version.dll` the launcher puts beside an edited `Discord.exe`
//! (`crates/inject/src/inside.rs`), so Discord loads Pandacord when something
//! other than the launcher starts it.
//!
//! It answers every call with the `version.dll` in System32. While Windows
//! loads it for Discord's main process it also queues an APC, which runs once
//! the OS loader finishes and before Discord's own code, as the launcher's
//! does, and loads `%LOCALAPPDATA%\Pandacord\phoenix.dll`. So updates to
//! Pandacord never have to touch this file.

#![cfg(windows)]

#[allow(dead_code, reason = "only the install's root is needed here")]
#[path = "../../inject/src/channel.rs"]
mod channel;
#[allow(dead_code, reason = "only what an edited Discord looks like is needed here")]
#[path = "../../inject/src/load_flags.rs"]
mod load_flags;

use std::{
   env,
   ffi::c_void,
   os::windows::ffi::OsStrExt as _,
   path::{
      Path,
      PathBuf,
   },
   ptr,
   sync::OnceLock,
};

/// How the launcher tells this file from another program's `version.dll`.
#[unsafe(no_mangle)]
pub static PANDACORD_VERSION_DLL: [u8; 22] = *b"pandacord-version-dll;";

/// Set by the launcher, which loads Pandacord into the Discord it starts.
/// Removed on sight, so a Discord that one starts later loads it here.
const LAUNCHED: &str = "PANDACORD_LAUNCHED";
/// Discord's crash reporter runs the same executable with this set.
const CRASH_REPORTER: &str = "DISCORD_DESKTOP_CRASH_REPORTER";
/// In Pandacord's folder while the user has this turned on.
const SETTING: &str = "inside-discord";

#[link(name = "kernel32")]
unsafe extern "system" {
   fn CreateMutexW(security: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
   fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
   fn GetCurrentThread() -> *mut c_void;
   fn GetLastError() -> u32;
   fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
   fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
   fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
   fn LoadLibraryW(name: *const u16) -> *mut c_void;
   fn QueueUserAPC(
      function: unsafe extern "system" fn(usize),
      thread: *mut c_void,
      data: usize,
   ) -> u32;
}

/// # Safety
///
/// Only the Windows loader calls this, under its loader lock.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
   const DLL_PROCESS_ATTACH: u32 = 1;

   if reason == DLL_PROCESS_ATTACH {
      // SAFETY: `module` is the HINSTANCE handed to DllMain.
      unsafe { DisableThreadLibraryCalls(module) };
      if wanted() {
         // SAFETY: `load` lives as long as the process, whose imports keep this
         // library mapped, and the pseudo handle names the calling thread. A
         // failure leaves Discord as it is without Pandacord.
         unsafe { QueueUserAPC(load, GetCurrentThread(), 0) };
      }
   }
   1
}

/// Whether this is the Discord to load Pandacord into: the edited executable
/// rather than one of the helpers beside it, and its first process rather than
/// one that hands a link to the Discord already open and exits, which
/// Pandacord would count as a crash.
fn wanted() -> bool {
   const ERROR_ALREADY_EXISTS: u32 = 183;

   if load_flags::running().is_none_or(|(_, flags)| flags != load_flags::EDITED)
      || env::var_os(CRASH_REPORTER).is_some()
   {
      return false;
   }
   let name = wide("Local\\PandacordInsideDiscord".as_ref());
   // SAFETY: a NUL-terminated name. The handle stays open until Discord exits,
   // which is what later processes see.
   let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
   // SAFETY: reads the calling thread's own error.
   let first = !mutex.is_null() && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
   let launched = env::var_os(LAUNCHED).is_some();
   // SAFETY: only the process's first thread runs while Windows loads its
   // imports.
   unsafe { env::remove_var(LAUNCHED) };
   first && !launched
}

unsafe extern "system" fn load(_: usize) {
   let Some(home) = env::var_os("LOCALAPPDATA")
      .filter(|dir| !dir.is_empty())
      .map(|dir| PathBuf::from(dir).join("Pandacord"))
   else {
      return;
   };
   let dll = home.join("phoenix.dll");
   if !home.join(SETTING).is_file() || !dll.is_file() {
      return;
   }
   let launcher = home.join("pandacord.exe");
   if launcher.is_file() {
      // SAFETY: runs on Discord's first thread before its own code.
      unsafe { restart_through(&launcher) };
   }
   // SAFETY: a NUL-terminated path. Without the library Discord starts plain.
   unsafe { LoadLibraryW(wide(&dll).as_ptr()) };
}

/// Leaves what the launcher would have, so restarts from inside Discord go
/// through it and come back to this install.
///
/// # Safety
///
/// No other thread reads the environment.
unsafe fn restart_through(launcher: &Path) {
   // SAFETY: the caller's.
   unsafe {
      env::set_var("PANDACORD_RESTART_EXE", launcher);
      env::set_var("PANDACORD_RESTART_ARGS", "--");
   }
   if let Ok(exe) = env::current_exe()
      && let Some(app) = exe.parent()
   {
      // SAFETY: the caller's.
      unsafe { env::set_var("PANDACORD_DISCORD", channel::root(app).unwrap_or(app)) };
   }
}

/// Windows' System32 directory, where the real `version.dll` lives.
fn system_dir() -> Option<PathBuf> {
   use std::os::windows::ffi::OsStringExt as _;

   let mut buffer = [0u16; 260];
   // SAFETY: `buffer` holds the 260 units passed, and the call writes no more.
   let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), 260) } as usize;
   (len != 0 && len < buffer.len())
      .then(|| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len])))
}

fn wide(text: &Path) -> Vec<u16> {
   text.as_os_str().encode_wide().chain([0]).collect()
}

/// `name` in System32's `version.dll`, null when it lacks it.
fn system(name: &std::ffi::CStr) -> usize {
   static LIBRARY: OnceLock<usize> = OnceLock::new();

   let library = *LIBRARY.get_or_init(|| {
      // The full path, not the bare name: this process already has a module
      // called version.dll (this one), and a by-name load would hand that back
      // and make every forward below recur into itself.
      let Some(path) = system_dir().map(|dir| dir.join("version.dll")) else {
         return 0;
      };
      // SAFETY: a NUL-terminated path to the real library.
      unsafe { LoadLibraryExW(wide(&path).as_ptr(), ptr::null_mut(), 0) }.addr()
   });
   // SAFETY: a loaded library, or null, which only fails, and a NUL-terminated
   // name.
   unsafe { GetProcAddress(ptr::without_provenance_mut(library), name.as_ptr().cast()) }.addr()
}

type Forwarded = unsafe extern "system" fn(
   usize,
   usize,
   usize,
   usize,
   usize,
   usize,
   usize,
   usize,
) -> usize;

/// Exports each name as a call into System32's library. All pass 8 arguments,
/// the most any takes (`VerInstallFileW`), since a function never looks at the
/// ones past its own.
macro_rules! forward {
   ($($name:ident)*) => {$(
      #[unsafe(no_mangle)]
      #[allow(non_snake_case, clippy::too_many_arguments, reason = "the system's own export")]
      unsafe extern "system" fn $name(
         a: usize,
         b: usize,
         c: usize,
         d: usize,
         e: usize,
         f: usize,
         g: usize,
         h: usize,
      ) -> usize {
         static TARGET: OnceLock<usize> = OnceLock::new();

         let name = concat!(stringify!($name), "\0");
         let target = *TARGET.get_or_init(|| {
            std::ffi::CStr::from_bytes_with_nul(name.as_bytes()).map_or(0, system)
         });
         if target == 0 {
            return 0;
         }
         // SAFETY: the system's function of this name, with the caller's
         // arguments in the registers and stack slots it reads them from.
         unsafe { std::mem::transmute::<usize, Forwarded>(target)(a, b, c, d, e, f, g, h) }
      }
   )*};
}

forward! {
   GetFileVersionInfoA GetFileVersionInfoByHandle GetFileVersionInfoExA GetFileVersionInfoExW
   GetFileVersionInfoSizeA GetFileVersionInfoSizeExA GetFileVersionInfoSizeExW
   GetFileVersionInfoSizeW GetFileVersionInfoW VerFindFileA VerFindFileW VerInstallFileA
   VerInstallFileW VerLanguageNameA VerLanguageNameW VerQueryValueA VerQueryValueW
}
