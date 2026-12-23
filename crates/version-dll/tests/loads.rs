//! Starts an executable that takes its imports from System32 only, as
//! `Discord.exe` does, with this `version.dll` beside it, and checks when
//! Pandacord's loader gets into it. Needs MSVC's linker, which writes the load
//! config the edit is made in.

#![cfg(all(windows, target_env = "msvc"))]

#[allow(dead_code, reason = "the test only edits a file")]
#[path = "../../inject/src/load_flags.rs"]
mod load_flags;

use std::{
   fs,
   path::{
      Path,
      PathBuf,
   },
   process::Command,
};

struct Setup {
   root: PathBuf,
}

impl Setup {
   fn new(name: &str) -> Self {
      let root = std::env::temp_dir().join(format!("pandacord-loads-{name}-{}", std::process::id()));
      let _ = fs::remove_dir_all(&root);
      let (app, home) = (root.join("app"), root.join("Pandacord"));
      fs::create_dir_all(&app).unwrap();
      fs::create_dir_all(&home).unwrap();
      let test = std::env::current_exe().unwrap();
      let built = test
         .ancestors()
         .find(|dir| dir.join("examples/probe.exe").is_file())
         .unwrap();
      fs::copy(built.join("examples/probe.exe"), app.join("Discord.exe")).unwrap();
      fs::copy(built.join("examples/version.dll"), app.join("version.dll")).unwrap();
      fs::copy(built.join("examples/stand_in_loader.dll"), home.join("phoenix.dll")).unwrap();
      fs::write(home.join("pandacord.exe"), "").unwrap();
      fs::write(home.join("inside-discord"), "").unwrap();
      Self { root }
   }

   fn edit(&self) {
      let exe = self.root.join("app/Discord.exe");
      let mut bytes = fs::read(&exe).unwrap();
      let at = usize::try_from(load_flags::find(&bytes).unwrap().file).unwrap();
      assert_eq!(bytes[at..at + 2], load_flags::SHIPPED.to_le_bytes());
      bytes[at..at + 2].copy_from_slice(&load_flags::EDITED.to_le_bytes());
      fs::write(exe, bytes).unwrap();
   }

   fn run(&self, args: &[&str], env: &[(&str, &str)]) -> String {
      let output = Command::new(self.root.join("app/Discord.exe"))
         .args(args)
         .envs(env.iter().copied())
         .env("LOCALAPPDATA", &self.root)
         .output()
         .unwrap();
      assert!(output.status.success(), "{output:?}");
      let text = String::from_utf8(output.stdout).unwrap();
      assert!(text.contains("version info: true"), "{text}");
      text
   }
}

/// One test, since every probe on this PC shares the name that marks the first
/// Discord.
#[test]
fn loads_pandacord_into_an_edited_discord_only() {
   const LOADED: &str = "STAND_IN_LOADED: true";

   let setup = Setup::new("edited");
   let plain = setup.run(&[], &[]);
   assert!(!plain.contains(LOADED), "loaded without the edit: {plain}");

   setup.edit();
   let text = setup.run(&[], &[]);
   assert!(text.contains(LOADED), "{text}");
   assert!(text.contains(r"Pandacord\pandacord.exe"), "{text}");
   assert!(text.contains(&format!("PANDACORD_DISCORD: {}", setup.root.join("app").display())), "{text}");

   // The launcher loads Pandacord into the ones it starts.
   let launched = setup.run(&[], &[("PANDACORD_LAUNCHED", "1")]);
   assert!(!launched.contains(LOADED), "{launched}");
   assert!(launched.contains("PANDACORD_LAUNCHED: \r\n") || launched.contains("PANDACORD_LAUNCHED: \n"));
   assert!(!setup.run(&[], &[("DISCORD_DESKTOP_CRASH_REPORTER", "1")]).contains(LOADED));
   assert_eq!(setup.run(&["twice"], &[]).matches(LOADED).count(), 1);

   fs::remove_file(setup.root.join("Pandacord/inside-discord")).unwrap();
   assert!(!setup.run(&[], &[]).contains(LOADED), "loaded while turned off");
   fs::remove_dir_all(&setup.root).unwrap();
}
