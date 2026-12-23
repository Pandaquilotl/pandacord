//! Where a 64-bit Windows executable keeps `DependentLoadFlags`, the folders
//! Windows takes its imports from. Shared by the launcher, which edits it in
//! `Discord.exe`, and by `crates/version-dll` and `crates/runtime-desktop`
//! (which include this file), which read it in the running Discord.

/// `LOAD_LIBRARY_SEARCH_SYSTEM32`, what Discord ships with.
pub const SHIPPED: u16 = 0x0800;
/// [`SHIPPED`] with `LOAD_LIBRARY_SEARCH_APPLICATION_DIR`, so a `version.dll`
/// beside `Discord.exe` is the one it loads.
pub const EDITED: u16 = 0x0A00;

/// Enough of a file for its headers and section table.
pub const HEADERS: usize = 0x1000;

/// Offset of `DependentLoadFlags` in `IMAGE_LOAD_CONFIG_DIRECTORY64`.
const FIELD: u32 = 0x4E;

/// The field's place in the file and in the mapped image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
   pub file: u64,
   pub rva:  u32,
}

/// Finds the field from the executable's first [`HEADERS`] bytes. `None` for
/// anything that isn't a 64-bit executable with a load config.
pub fn find(headers: &[u8]) -> Option<Place> {
   /// The load config's entry in the data directories, 8 bytes each.
   const LOAD_CONFIG: u32 = 10;
   const SECTION: usize = 40;

   let pe = usize::try_from(dword(headers, 0x3C)?).ok()?;
   if headers.get(..2)? != b"MZ" || headers.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
      return None;
   }
   let sections = usize::from(word(headers, pe + 6)?);
   let optional = pe + 24;
   let directories = dword(headers, optional + 108)?;
   if word(headers, optional)? != 0x20B || directories <= LOAD_CONFIG {
      return None;
   }
   let entry = optional + 112 + LOAD_CONFIG as usize * 8;
   let (config, size) = (dword(headers, entry)?, dword(headers, entry + 4)?);
   if config == 0 || size < FIELD + 2 {
      return None;
   }
   let rva = config.checked_add(FIELD)?;
   let table = optional + usize::from(word(headers, pe + 20)?);
   (0..sections).find_map(|index| {
      let section = table + index * SECTION;
      let start = dword(headers, section + 12)?;
      let len = dword(headers, section + 16)?;
      let raw = dword(headers, section + 20)?;
      let within = rva.checked_sub(start)?;
      (within.checked_add(2)? <= len).then(|| Place {
         file: u64::from(raw) + u64::from(within),
         rva,
      })
   })
}

fn word(bytes: &[u8], at: usize) -> Option<u16> {
   Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

fn dword(bytes: &[u8], at: usize) -> Option<u32> {
   Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

/// The field's value in this process's executable, as Windows loaded it.
#[cfg(windows)]
#[allow(dead_code, reason = "the launcher only edits files")]
pub fn running() -> Option<(Place, u16)> {
   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
   }

   // SAFETY: a null name asks for this process's executable.
   let base = unsafe { GetModuleHandleW(std::ptr::null()) }.cast_const().cast::<u8>();
   if base.is_null() {
      return None;
   }
   // SAFETY: Windows maps an executable's headers in a page of their own.
   let place = find(unsafe { std::slice::from_raw_parts(base, HEADERS) })?;
   // SAFETY: the load config lies in one of the executable's mapped sections.
   let flags = unsafe { base.add(place.rva as usize).cast::<u16>().read_unaligned() };
   Some((place, flags))
}
