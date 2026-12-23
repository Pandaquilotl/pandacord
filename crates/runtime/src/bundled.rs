//! The plugins Pandacord carries inside its own library, and the move onto
//! them from the plugin repository they came from before.
//!
//! They stay off until the user turns them on. A plugin installed from one of
//! [`repos::RETIRED`] becomes the bundled one of its name: its file goes to
//! `replaced-plugins`, and it is on or off as it was. Settings and storage are
//! kept by plugin name, so they carry over, with the settings in [`RENAMED`]
//! moved to the bundled plugin's own keys. A file the user installed any other
//! way still replaces the bundled plugin.

use std::{
   collections::{
      BTreeMap,
      BTreeSet,
   },
   fs,
   io::{
      self,
      ErrorKind,
   },
   path::Path,
};

use serde_json::{
   Map,
   Value,
};

use crate::{
   Error,
   Header,
   atomic_file,
   io_error,
   repos,
   update,
   wasm,
};

const CHOICES: &str = "plugins.json";
const REPLACED: &str = "replaced-plugins";

/// A setting a JavaScript plugin kept under another key than the bundled
/// plugin that takes its place.
struct Renamed {
   plugin: &'static str,
   from:   &'static str,
   to:     &'static str,
   /// The choices whose values differ too, old and new.
   values: &'static [(&'static str, &'static str)],
}

const fn renamed(plugin: &'static str, from: &'static str, to: &'static str) -> Renamed {
   Renamed {
      plugin,
      from,
      to,
      values: &[],
   }
}

const RENAMED: [Renamed; 14] = [
   Renamed {
      plugin: "anonymise-file-names",
      from:   "style",
      to:     "method",
      values: &[("fixed", "consistent"), ("time", "timestamp")],
   },
   renamed("anonymise-file-names", "length", "randomisedLength"),
   renamed("anonymise-file-names", "name", "consistent"),
   renamed("block-keywords", "words", "blockedWords"),
   renamed("disable-call-idle", "dms", "dmCall"),
   renamed("disable-call-idle", "servers", "guildAfk"),
   renamed("message-latency", "seconds", "threshold"),
   renamed("new-guild-settings", "mute", "guild"),
   renamed("new-guild-settings", "roles", "role"),
   renamed("no-pending-count", "friends", "friendRequests"),
   renamed("no-pending-count", "messages", "messageRequests"),
   renamed("silent-typing", "hide", "enabled"),
   renamed("silent-typing", "button", "show_button"),
   renamed("translate", "language", "target"),
];

/// Moves what the user set for `plugin` onto the keys of [`RENAMED`].
fn rename_settings(choices: &mut Map<String, Value>, plugin: &str) {
   let Some(settings) = choices
      .get_mut("settings")
      .and_then(|all| all.get_mut(plugin))
      .and_then(Value::as_object_mut)
   else {
      return;
   };
   for rename in RENAMED.iter().filter(|rename| rename.plugin == plugin) {
      let Some(value) = settings.remove(rename.from) else {
         continue;
      };
      let value = rename
         .values
         .iter()
         .find(|(old, _)| value == *old)
         .map_or_else(|| value.clone(), |&(_, new)| new.into());
      settings.entry(rename.to).or_insert(value);
   }
}

/// The JSON object in `path`, empty when there is no file.
fn object(path: &Path) -> Result<Map<String, Value>, Error> {
   match fs::read(path) {
      Ok(bytes) => {
         serde_json::from_slice(&bytes)
            .map_err(|err| io_error(path)(io::Error::new(ErrorKind::InvalidData, err)))
      },
      Err(err) if err.kind() == ErrorKind::NotFound => Ok(Map::new()),
      Err(err) => Err(io_error(path)(err)),
   }
}

fn write(path: &Path, value: &impl serde::Serialize) -> Result<(), Error> {
   let bytes = serde_json::to_vec_pretty(value)
      .map_err(|err| io_error(path)(io::Error::new(ErrorKind::InvalidData, err)))?;
   atomic_file::write_if_changed(path, &bytes).map_err(io_error(path))
}

fn names(choices: &Map<String, Value>, key: &str) -> BTreeSet<String> {
   choices
      .get(key)
      .and_then(Value::as_array)
      .into_iter()
      .flatten()
      .filter_map(Value::as_str)
      .map(str::to_owned)
      .collect()
}

/// Whether the plugin file at `path` stays off until the user turns it on.
fn default_off(path: &Path) -> Result<bool, Error> {
   let bytes = fs::read(path).map_err(io_error(path))?;
   Ok(if bytes.starts_with(crate::WASM_MAGIC) {
      wasm::default_off(&bytes)
   } else {
      Header::from(String::from_utf8_lossy(&bytes).as_ref()).default_off
   })
}

/// Moves each plugin of `bundled` that a retired repository installed under
/// `home` onto its bundled copy. Runs before any plugin loads.
///
/// The switches are written first and the sources last, so one cut short
/// starts over at the next launch and ends the same.
pub fn take_over(home: &Path, bundled: &BTreeSet<&str>) -> Result<(), Error> {
   let sources_path = home.join(repos::SOURCES_FILE);
   let mut sources = object(&sources_path)?;
   let moving = sources
      .iter()
      .filter(|(name, repo)| {
         bundled.contains(name.as_str()) && repo.as_str().is_some_and(repos::is_retired)
      })
      .map(|(name, _)| name.clone())
      .collect::<Vec<_>>();
   if moving.is_empty() {
      return Ok(());
   }

   let plugins = home.join("plugins");
   let mut files = BTreeMap::new();
   for name in &moving {
      for extension in ["wasm", "js"] {
         let file = format!("{name}.{extension}");
         if plugins.join(&file).exists() {
            files.entry(name.as_str()).or_insert_with(Vec::new).push(file);
         }
      }
   }

   let choices_path = home.join(CHOICES);
   let mut choices = object(&choices_path)?;
   let disabled = names(&choices, "disabled");
   let mut enabled = names(&choices, "enabled");
   for (&name, files) in &files {
      if files.iter().all(|file| Path::new(file).extension().is_some_and(|kind| kind == "js")) {
         rename_settings(&mut choices, name);
      }
      // The wasm copy is the one that ran where both exist.
      if !disabled.contains(name) && !default_off(&plugins.join(&files[0]))? {
         enabled.insert(name.to_owned());
      }
   }
   choices.insert("enabled".to_owned(), enabled.into_iter().collect());
   write(&choices_path, &choices)?;

   let replaced = home.join(REPLACED);
   fs::create_dir_all(&replaced).map_err(io_error(&replaced))?;
   for file in files.values().flatten() {
      let from = plugins.join(file);
      fs::rename(&from, replaced.join(file)).map_err(io_error(&from))?;
   }
   for name in &moving {
      update::discard_staged(home, name)?;
      sources.remove(name);
   }
   write(&sources_path, &sources)?;
   log::info!("now running the bundled copies of {moving:?}");
   Ok(())
}

#[cfg(test)]
mod tests {
   use super::*;

   const OFFICIAL: &str =
      "https://github.com/xBandaku/pandacord-plugins/releases/latest/download/external.json";

   struct Home(std::path::PathBuf);

   impl Home {
      fn new(test: &str) -> Self {
         let dir = std::env::temp_dir().join(format!("pandacord-{test}-{}", std::process::id()));
         let _ = fs::remove_dir_all(&dir);
         fs::create_dir_all(dir.join("plugins")).unwrap();
         Self(dir)
      }

      fn write(&self, file: &str, text: &str) {
         fs::write(self.0.join(file), text).unwrap();
      }

      fn json(&self, file: &str) -> Value {
         serde_json::from_slice(&fs::read(self.0.join(file)).unwrap()).unwrap()
      }

      fn has(&self, file: &str) -> bool {
         self.0.join(file).exists()
      }
   }

   impl Drop for Home {
      fn drop(&mut self) {
         let _ = fs::remove_dir_all(&self.0);
      }
   }

   #[test]
   fn installed_plugins_become_the_bundled_ones_as_they_were() {
      let home = Home::new("take-over");
      for name in ["on", "off", "mine", "gone"] {
         home.write(&format!("plugins/{name}.js"), "// @version 1.0.0\n");
      }
      home.write("plugins/quiet.js", "// @enabled false\n");
      home.write(
         "plugins.json",
         r#"{"disabled":["off"],"enabled":["other"],"settings":{"on":{"key":true}},"staff":true}"#,
      );
      let sources = serde_json::json!({
         "on": OFFICIAL, "off": OFFICIAL, "quiet": OFFICIAL, "gone": OFFICIAL,
         "mine": "https://example.com/index.json",
      });
      home.write("plugin-sources.json", &sources.to_string());

      let bundled = BTreeSet::from(["on", "off", "quiet", "mine", "new"]);
      take_over(&home.0, &bundled).unwrap();
      let expected = serde_json::json!({
         "disabled": ["off"],
         "enabled": ["on", "other"],
         "settings": {"on": {"key": true}},
         "staff": true,
      });
      assert_eq!(home.json("plugins.json"), expected);
      for name in ["on", "off", "quiet"] {
         assert!(!home.has(&format!("plugins/{name}.js")), "{name}");
         assert!(home.has(&format!("replaced-plugins/{name}.js")), "{name}");
      }
      // Not bundled, and from the user's own repository.
      assert!(home.has("plugins/gone.js") && home.has("plugins/mine.js"));
      let left = home.json("plugin-sources.json");
      assert_eq!(left.as_object().unwrap().keys().collect::<Vec<_>>(), ["gone", "mine"]);

      // A second launch changes nothing, so a plugin turned off since stays off.
      home.write("plugins.json", r#"{"enabled":[]}"#);
      take_over(&home.0, &bundled).unwrap();
      assert_eq!(home.json("plugins.json"), serde_json::json!({"enabled": []}));
   }

   #[test]
   fn a_javascript_plugins_settings_move_to_the_bundled_ones_keys() {
      let home = Home::new("take-over-settings");
      home.write("plugins/anonymise-file-names.js", "");
      home.write("plugins/translate.wasm", "\0asm");
      let settings = serde_json::json!({
         "anonymise-file-names": {"style": "fixed", "name": "cat", "other": 1},
         "translate": {"language": "de"},
      });
      home.write("plugins.json", &serde_json::json!({ "settings": settings }).to_string());
      let sources =
         serde_json::json!({ "anonymise-file-names": OFFICIAL, "translate": OFFICIAL });
      home.write("plugin-sources.json", &sources.to_string());

      take_over(&home.0, &BTreeSet::from(["anonymise-file-names", "translate"])).unwrap();
      let expected = serde_json::json!({
         "anonymise-file-names": {"method": "consistent", "consistent": "cat", "other": 1},
         "translate": {"language": "de"},
      });
      assert_eq!(home.json("plugins.json")["settings"], expected);
   }

   #[test]
   fn a_choices_file_that_does_not_parse_moves_nothing() {
      let home = Home::new("take-over-broken");
      home.write("plugins/on.js", "");
      home.write("plugins.json", "{");
      home.write("plugin-sources.json", &serde_json::json!({ "on": OFFICIAL }).to_string());
      assert!(take_over(&home.0, &BTreeSet::from(["on"])).is_err());
      assert!(home.has("plugins/on.js"));
   }
}
