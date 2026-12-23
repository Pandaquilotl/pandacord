//! Stands in for `Discord.exe` in `tests/loads.rs`: imports `version.dll`,
//! takes imports from System32 only until the test edits it, and prints what
//! its own code finds once it runs.

#[cfg(windows)]
fn main() {
   #[link(name = "version")]
   unsafe extern "system" {
      fn GetFileVersionInfoSizeW(name: *const u16, handle: *mut u32) -> u32;
   }

   let name: Vec<u16> = "kernel32.dll\0".encode_utf16().collect();
   // SAFETY: a NUL-terminated name, and a null handle is allowed.
   let size = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), std::ptr::null_mut()) };
   println!("version info: {}", size > 0);
   for name in ["STAND_IN_LOADED", "PANDACORD_LAUNCHED", "PANDACORD_RESTART_EXE", "PANDACORD_DISCORD"]
   {
      println!("{name}: {}", std::env::var(name).unwrap_or_default());
   }
   // A second one, as when a link opens while Discord runs.
   if std::env::args().nth(1).as_deref() == Some("twice") {
      let status = std::process::Command::new(std::env::current_exe().unwrap())
         .env_remove("STAND_IN_LOADED")
         .status();
      assert!(status.is_ok_and(|status| status.success()));
   }
}

#[cfg(not(windows))]
fn main() {}
