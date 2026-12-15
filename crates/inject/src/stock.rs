//! Discord's standard (Electron) installs, which Pandacord never changes. It
//! only finds them, so `--switch` can close one before it starts Discord
//! Phoenix and start one after it closes Phoenix.
//!
//! The updater keeps each install as `<root>\Update.exe` beside one
//! `app-<version>` folder per build, and starts the newest with
//! `Update.exe --processStart <exe>`.

use std::{
   fs,
   io,
   path::{
      Path,
      PathBuf,
   },
   process::Command,
};

/// Each install's folder under `%LOCALAPPDATA%`, its name for a person, and
/// its executable.
const FLAVORS: [(&str, &str, &str); 3] = [
   ("Discord", "Discord", "Discord.exe"),
   ("DiscordPTB", "Discord PTB", "DiscordPTB.exe"),
   ("DiscordCanary", "Discord Canary", "DiscordCanary.exe"),
];

/// Prefix of the build folders the updater unpacks.
const BUILD_PREFIX: &str = "app-";

/// One standard Discord install.
#[derive(Debug)]
pub struct Stock {
   pub root:  PathBuf,
   /// The name a person knows it by.
   pub label: &'static str,
   /// Its executable's file name, which `Update.exe` starts.
   pub name:  &'static str,
   /// The newest build's executable.
   pub exe:   PathBuf,
}

impl Stock {
   /// Starts it through its updater, like its own shortcut does. It does not
   /// wait for it.
   pub fn start(&self) -> io::Result<()> {
      Command::new(self.root.join("Update.exe"))
         .arg("--processStart")
         .arg(self.name)
         .spawn()
         .map(drop)
   }
}

/// The version in a build folder's name, `app-1.0.9170`.
fn build_version(name: &str) -> Option<Vec<u32>> {
   name
      .strip_prefix(BUILD_PREFIX)?
      .split('.')
      .map(|part| part.parse().ok())
      .collect()
}

/// The executable `name` in the newest build folder of `root` that holds it.
fn newest(root: &Path, name: &str) -> Option<PathBuf> {
   fs::read_dir(root)
      .ok()?
      .filter_map(Result::ok)
      .filter_map(|entry| {
         let version = build_version(entry.file_name().to_str()?)?;
         let exe = entry.path().join(name);
         exe.is_file().then_some((version, exe))
      })
      .max_by(|(left, _), (right, _)| left.cmp(right))
      .map(|(_, exe)| exe)
}

/// The standard installs under `local`, Stable first. One counts only with
/// its updater and a build holding its executable, so a leftover data folder
/// is not one.
#[must_use]
pub fn find(local: &Path) -> Vec<Stock> {
   FLAVORS
      .iter()
      .filter_map(|&(dir, label, name)| {
         let root = local.join(dir);
         if !root.join("Update.exe").is_file() {
            return None;
         }
         let exe = newest(&root, name)?;
         Some(Stock {
            root,
            label,
            name,
            exe,
         })
      })
      .collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   fn install(local: &Path, dir: &str, exe: &str, builds: &[&str]) {
      let root = local.join(dir);
      fs::create_dir_all(&root).unwrap();
      fs::write(root.join("Update.exe"), b"").unwrap();
      for build in builds {
         fs::create_dir_all(root.join(build)).unwrap();
         fs::write(root.join(build).join(exe), b"").unwrap();
      }
   }

   fn scratch(name: &str) -> PathBuf {
      let dir = std::env::temp_dir().join(format!("pandacord-stock-{name}-{}", std::process::id()));
      let _ = fs::remove_dir_all(&dir);
      fs::create_dir_all(&dir).unwrap();
      dir
   }

   #[test]
   fn reads_build_folder_versions() {
      assert_eq!(build_version("app-1.0.9170"), Some(vec![1, 0, 9170]));
      assert_eq!(build_version("phoenix-2.0.1"), None);
      assert_eq!(build_version("app-1.x"), None);
      assert_eq!(build_version("packages"), None);
   }

   #[test]
   fn finds_the_newest_build_by_number_not_by_text() {
      let local = scratch("newest");
      install(&local, "Discord", "Discord.exe", &["app-1.0.9", "app-1.0.10", "app-1.0.2"]);
      let found = find(&local);
      assert_eq!(found.len(), 1);
      assert_eq!(found[0].label, "Discord");
      assert!(found[0].exe.ends_with(Path::new("app-1.0.10").join("Discord.exe")));
      let _ = fs::remove_dir_all(&local);
   }

   #[test]
   fn lists_each_install_and_skips_leftovers() {
      let local = scratch("several");
      install(&local, "Discord", "Discord.exe", &["app-1.0.1"]);
      install(&local, "DiscordCanary", "DiscordCanary.exe", &["app-1.0.5"]);
      // No updater: data left behind by an uninstall.
      fs::create_dir_all(local.join("DiscordPTB").join("app-1.0.3")).unwrap();
      // An updater with no build, and a Phoenix install, which is not one.
      install(&local, "DiscordPhoenix", "Discord.exe", &[]);
      let labels: Vec<_> = find(&local).iter().map(|stock| stock.label).collect();
      assert_eq!(labels, ["Discord", "Discord Canary"]);
      let _ = fs::remove_dir_all(&local);
   }

   #[test]
   fn an_empty_folder_holds_no_install() {
      let local = scratch("empty");
      fs::create_dir_all(local.join("Discord")).unwrap();
      assert_eq!(find(&local).len(), 0);
      let _ = fs::remove_dir_all(&local);
   }
}
