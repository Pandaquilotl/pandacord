//! Loading Pandacord when something other than the launcher starts Discord,
//! off unless the user turns it on (`--manage`).
//!
//! `Discord.exe` takes its imports, `version.dll` among them, from System32
//! only. [`edit`] changes the one byte that says so (`load_flags.rs`), so it
//! takes the `version.dll` put beside it first (`crates/version-dll`), which
//! loads Pandacord. The edit breaks Discord's signature, which only Krisp
//! minds, and the runtime answers it (`crates/runtime-desktop/src/inside.rs`).
//! [`restore`] puts back the bytes Discord shipped, signature included.
//!
//! Only Stable builds Pandacord is tested with are edited. Discord's updater
//! brings each build as a new, unedited one, which the launcher edits when it
//! starts it or once Discord closes (`--edit-discord`), never while Discord runs:
//! Discord checks the signature of a build it is about to switch to.

use std::{
   fs::{
      self,
      File,
      OpenOptions,
   },
   io::{
      self,
      Read as _,
      Seek as _,
      SeekFrom,
      Write as _,
   },
   path::Path,
};

use crate::load_flags::{
   self,
   EDITED,
   SHIPPED,
};

/// The name Windows looks for, and so the only one that works in Discord's
/// folder.
const LIBRARY: &str = "version.dll";
/// The launcher's own copy. Named apart from [`LIBRARY`], which the launcher
/// imports too and would take from its folder.
pub const KEPT: &str = "pandacord-version.dll";
/// In Pandacord's home while this is turned on. `crates/version-dll` and the
/// runtime look for it too.
const SETTING: &str = "inside-discord";
/// Left beside a `Discord.exe` that [`edit`] changed. An antivirus may take the
/// library away, and the edit still has to come out.
const RECORD: &str = "edited-by-pandacord.txt";
/// What every build of `crates/version-dll` holds.
const MARK: &[u8] = b"pandacord-version-dll;";

pub fn is_on(home: &Path) -> bool {
   home.join(SETTING).is_file()
}

pub fn turn(home: &Path, on: bool) -> io::Result<()> {
   let setting = home.join(SETTING);
   if on {
      return fs::create_dir_all(home).and_then(|()| fs::write(setting, ""));
   }
   match fs::remove_file(setting) {
      Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
      _ => Ok(()),
   }
}

/// Whether the Discord in `app` is a Stable build, by its packaging file.
pub fn is_stable(app: &Path) -> bool {
   fs::read_to_string(app.join("discord-packaging.json"))
      .is_ok_and(|json| crate::loaders::string_after(&json, "\"channel\"") == Some("stable"))
}

/// Whether `bytes` are a build of `crates/version-dll`.
pub fn is_library(bytes: &[u8]) -> bool {
   bytes.starts_with(b"MZ") && bytes.windows(MARK.len()).any(|window| window == MARK)
}

/// Whether `exe` takes its `version.dll` from its own folder.
pub fn is_edited(exe: &Path) -> bool {
   File::open(exe)
      .and_then(|mut file| flags(&mut file))
      .is_ok_and(|(_, flags)| flags == EDITED)
}

/// Puts `library` beside `exe` and makes Discord load it. Discord must be
/// closed. A `version.dll` someone else put there stays, as does a Discord whose
/// setting isn't the one it has always shipped with.
pub fn edit(exe: &Path, library: &[u8]) -> io::Result<()> {
   let beside = exe.with_file_name(LIBRARY);
   if beside.exists() && !is_library(&fs::read(&beside)?) {
      return Err(io::Error::other(format!(
         "another program's version.dll is already in {}",
         beside.display()
      )));
   }
   let mut file = OpenOptions::new().read(true).write(true).open(exe)?;
   let (at, flags) = flags(&mut file)?;
   if flags != SHIPPED && flags != EDITED {
      return Err(io::Error::other(format!("this Discord.exe isn't laid out as expected ({flags:#x})")));
   }
   fs::write(
      exe.with_file_name(RECORD),
      "Pandacord changed one byte of Discord.exe and added version.dll here. Pandacord.exe \
       --manage undoes both.\n",
   )?;
   // Before the flags, so Discord never looks for a library that isn't there.
   fs::write(beside, library)?;
   write_flags(&mut file, at, EDITED)
}

/// Undoes [`edit`]. Discord must be closed. One that was never edited is left
/// as it is.
pub fn restore(exe: &Path) -> io::Result<()> {
   let record = exe.with_file_name(RECORD);
   if !record.is_file() {
      return Ok(());
   }
   // A build installed over this one brings its own, unedited executable.
   if is_edited(exe) {
      let mut file = OpenOptions::new().read(true).write(true).open(exe)?;
      let (at, _) = flags(&mut file)?;
      write_flags(&mut file, at, SHIPPED)?;
   }
   let beside = exe.with_file_name(LIBRARY);
   if beside.is_file() && is_library(&fs::read(&beside)?) {
      fs::remove_file(beside)?;
   }
   fs::remove_file(record)
}

fn flags(file: &mut File) -> io::Result<(u64, u16)> {
   let mut headers = Vec::new();
   (&*file)
      .take(load_flags::HEADERS as u64)
      .read_to_end(&mut headers)?;
   let place = load_flags::find(&headers)
      .ok_or_else(|| io::Error::other("Discord.exe isn't a program Pandacord can read"))?;
   file.seek(SeekFrom::Start(place.file))?;
   let mut value = [0; 2];
   file.read_exact(&mut value)?;
   Ok((place.file, u16::from_le_bytes(value)))
}

fn write_flags(file: &mut File, at: u64, flags: u16) -> io::Result<()> {
   file.seek(SeekFrom::Start(at))?;
   file.write_all(&flags.to_le_bytes())?;
   file.sync_all()
}

#[cfg(test)]
mod tests {
   use std::path::PathBuf;

   use super::*;

   /// Where [`program`] keeps the flags.
   const AT: usize = 0x44E;

   /// The least of a 64-bit executable that [`load_flags::find`] reads: one
   /// section at 0x1000, 0x400 in the file, holding a load config.
   fn program(flags: u16) -> Vec<u8> {
      let mut bytes = vec![0u8; 0x600];
      let mut put = |at: usize, value: &[u8]| bytes[at..at + value.len()].copy_from_slice(value);
      put(0, b"MZ");
      put(0x3C, &0x80u32.to_le_bytes());
      put(0x80, b"PE\0\0");
      put(0x86, &1u16.to_le_bytes());
      put(0x94, &0xF0u16.to_le_bytes());
      put(0x98, &0x20Bu16.to_le_bytes());
      put(0x98 + 108, &16u32.to_le_bytes());
      put(0x98 + 112 + 80, &0x1000u32.to_le_bytes());
      put(0x98 + 112 + 84, &0x140u32.to_le_bytes());
      let section = 0x98 + 0xF0;
      put(section + 12, &0x1000u32.to_le_bytes());
      put(section + 16, &0x200u32.to_le_bytes());
      put(section + 20, &0x400u32.to_le_bytes());
      put(AT, &flags.to_le_bytes());
      bytes
   }

   fn scratch(name: &str, flags: u16) -> PathBuf {
      let dir = std::env::temp_dir().join(format!("pandacord-inside-{name}-{}", std::process::id()));
      let _ = fs::remove_dir_all(&dir);
      fs::create_dir_all(&dir).unwrap();
      let exe = dir.join("Discord.exe");
      fs::write(&exe, program(flags)).unwrap();
      exe
   }

   fn library() -> Vec<u8> {
      [b"MZ..", MARK].concat()
   }

   #[test]
   fn finds_the_flags() {
      let place = load_flags::find(&program(SHIPPED)).unwrap();
      assert_eq!((place.file, place.rva), (AT as u64, 0x104E));
      let whole = program(SHIPPED);
      for len in 0..whole.len() {
         // Never past the end, however little there is.
         let _ = load_flags::find(&whole[..len]);
      }
      assert_eq!(load_flags::find(b"<html>"), None);
      let mut wild = program(SHIPPED);
      wild[0x3C..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
      assert_eq!(load_flags::find(&wild), None);
   }

   #[test]
   fn an_edit_changes_one_byte_and_comes_back_out() {
      let exe = scratch("edit", SHIPPED);
      let before = fs::read(&exe).unwrap();
      assert!(!is_edited(&exe));
      edit(&exe, &library()).unwrap();
      assert!(is_edited(&exe));
      let after = fs::read(&exe).unwrap();
      let changed: Vec<usize> = (0..before.len()).filter(|&at| before[at] != after[at]).collect();
      assert_eq!(changed, [AT + 1]);
      // Again, with a newer library.
      let newer = [library(), b"newer".to_vec()].concat();
      edit(&exe, &newer).unwrap();
      assert_eq!(fs::read(exe.with_file_name(LIBRARY)).unwrap(), newer);
      restore(&exe).unwrap();
      assert_eq!(fs::read(&exe).unwrap(), before);
      assert_eq!(fs::read_dir(exe.parent().unwrap()).unwrap().count(), 1);
      restore(&exe).unwrap();
      // An antivirus took the library.
      edit(&exe, &library()).unwrap();
      fs::remove_file(exe.with_file_name(LIBRARY)).unwrap();
      restore(&exe).unwrap();
      assert_eq!(fs::read(&exe).unwrap(), before);
      fs::remove_dir_all(exe.parent().unwrap()).unwrap();
   }

   #[test]
   fn leaves_what_it_does_not_know() {
      // Someone else's library, and so someone else's edit.
      let exe = scratch("foreign", EDITED);
      let theirs = exe.with_file_name(LIBRARY);
      fs::write(&theirs, "MZ theirs").unwrap();
      assert!(edit(&exe, &library()).is_err());
      restore(&exe).unwrap();
      assert!(is_edited(&exe) && theirs.is_file());
      fs::remove_dir_all(exe.parent().unwrap()).unwrap();

      let exe = scratch("odd", 0x0100);
      assert!(edit(&exe, &library()).is_err());
      assert!(!exe.with_file_name(LIBRARY).exists());
      fs::remove_dir_all(exe.parent().unwrap()).unwrap();
   }

   #[test]
   fn reads_the_channel() {
      let exe = scratch("channel", SHIPPED);
      let app = exe.parent().unwrap();
      assert!(!is_stable(app));
      for (channel, stable) in [("stable", true), ("canary", false)] {
         let json = format!(r#"{{"bundle_id": null, "channel": "{channel}", "version": 2}}"#);
         fs::write(app.join("discord-packaging.json"), json).unwrap();
         assert_eq!(is_stable(app), stable);
      }
      fs::remove_dir_all(app).unwrap();
   }

   #[test]
   fn turns_on_and_off() {
      let exe = scratch("setting", SHIPPED);
      let home = exe.with_file_name("Pandacord");
      assert!(!is_on(&home));
      turn(&home, false).unwrap();
      turn(&home, true).unwrap();
      assert!(is_on(&home));
      turn(&home, false).unwrap();
      assert!(!is_on(&home));
      fs::remove_dir_all(exe.parent().unwrap()).unwrap();
   }
}
