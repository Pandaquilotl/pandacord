//! Pandacord's entry in Windows' list of installed apps, where Modify and
//! Uninstall both open the installer window (`--manage`). It opens that window
//! without a shortcut of its own, also when Discord doesn't start.

use std::{
   ffi::c_void,
   io,
   os::windows::ffi::OsStrExt as _,
   path::Path,
};

/// `HKEY_CURRENT_USER`, a sign-extended predefined handle.
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Pandacord";

#[link(name = "advapi32")]
unsafe extern "system" {
   fn RegSetKeyValueW(
      key: isize,
      sub_key: *const u16,
      value: *const u16,
      kind: u32,
      data: *const c_void,
      size: u32,
   ) -> i32;
   fn RegDeleteKeyW(key: isize, sub_key: *const u16) -> i32;
}

/// Lists Pandacord, with the installed `launcher` in `home`.
pub fn list(home: &Path, launcher: &Path) -> io::Result<()> {
   const REG_SZ: u32 = 1;
   const REG_DWORD: u32 = 4;
   let launcher = launcher.display();
   let manage = format!("\"{launcher}\" --manage");
   for (name, text) in [
      ("DisplayName", "Pandacord"),
      ("DisplayIcon", &launcher.to_string()),
      ("InstallLocation", &home.display().to_string()),
      ("ModifyPath", &manage),
      ("UninstallString", &manage),
   ] {
      let text: Vec<u8> = wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
      set(name, REG_SZ, &text)?;
   }
   set("NoRepair", REG_DWORD, &1u32.to_le_bytes())
}

/// Takes Pandacord off the list.
pub fn unlist() {
   // SAFETY: a NUL-terminated string that outlives the call. A key that isn't
   // there is not an error worth reporting.
   unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
}

fn set(name: &str, kind: u32, data: &[u8]) -> io::Result<()> {
   let size = u32::try_from(data.len()).map_err(io::Error::other)?;
   // SAFETY: both strings are NUL-terminated, and they and the `size` bytes of
   // data outlive the call.
   let status = unsafe {
      RegSetKeyValueW(
         HKEY_CURRENT_USER,
         wide(KEY).as_ptr(),
         wide(name).as_ptr(),
         kind,
         data.as_ptr().cast(),
         size,
      )
   };
   if status == 0 {
      Ok(())
   } else {
      Err(io::Error::from_raw_os_error(status))
   }
}

fn wide(text: &str) -> Vec<u16> {
   std::ffi::OsStr::new(text).encode_wide().chain([0]).collect()
}
