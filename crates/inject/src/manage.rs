//! The text and choices of the installer window (`--manage`): what is
//! installed, and the actions that make sense for it. The window and what each
//! action does are in `main.rs`.

use std::path::PathBuf;

/// What Pandacord found on this PC.
pub struct State {
   /// The Discord Phoenix folder Pandacord starts.
   pub app:             PathBuf,
   /// The installed runtime's version, empty when it doesn't say.
   pub runtime:         Option<String>,
   /// Phoenix's version, when it is installed.
   pub phoenix:         Option<String>,
   pub phoenix_running: bool,
   pub inside:          Inside,
   /// Names of the standard Discord installs found, which one can switch to.
   pub stock:           Vec<&'static str>,
}

/// Whether Discord loads Pandacord when something other than the launcher
/// starts it (`inside.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inside {
   /// This Discord isn't a Stable build.
   Unavailable,
   Off,
   On,
   /// Turned on, and this Discord doesn't load Pandacord yet.
   Waiting,
}

/// One thing the window can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
   Start,
   /// Starts Discord past the access gate only, for when the plugin runtime
   /// crashes on a Discord build it doesn't know yet.
   StartWithoutPlugins,
   InstallDiscord,
   /// Turns [`Inside`] on or off.
   Inside(bool),
   Repair,
   SwitchToStock,
   OpenData,
   Uninstall,
}

impl State {
   /// The lines under the window's heading.
   #[must_use]
   pub fn status(&self) -> String {
      let phoenix = match (&self.phoenix, self.phoenix_running) {
         (Some(version), true) => format!("Discord {version}, open now"),
         (Some(version), false) => format!("Discord {version}"),
         (None, _) => "Discord Phoenix isn't installed yet".to_owned(),
      };
      let runtime = self.runtime.as_ref().map_or_else(
         || "Plugin runtime missing, downloaded on the next start".to_owned(),
         |version| format!("Plugin runtime {version}").trim_end().to_owned(),
      );
      format!("{phoenix}\n{runtime}\n{}", self.app.display())
   }

   /// The actions to offer, each with its button's text: a title, then for the
   /// ones in the list a line saying what it does.
   #[must_use]
   pub fn actions(&self) -> Vec<(Action, String)> {
      let mut actions = vec![(
         Action::Start,
         "Start Discord with Pandacord".to_owned(),
      )];
      actions.push((
         Action::StartWithoutPlugins,
         "Start without plugins\nFor when Discord crashes with Pandacord".to_owned(),
      ));
      actions.push((
         Action::InstallDiscord,
         if self.phoenix.is_some() {
            "Replace Discord Phoenix\nPick another build. Your login and settings stay"
         } else {
            "Install Discord Phoenix\nDownloads the build you pick from Discord's servers"
         }
         .to_owned(),
      ));
      let inside = match self.inside {
         Inside::Unavailable => None,
         Inside::Off => Some((true, "Edits Discord.exe so that Pandacord always loads")),
         Inside::On => Some((false, "Pandacord loads whichever way Discord is opened")),
         Inside::Waiting => {
            Some((
               false,
               "Takes effect the next time you start a supported Discord Stable with Pandacord",
            ))
         },
      };
      if let Some((turn, note)) = inside {
         actions.push((Action::Inside(turn), format!("Load Pandacord inside Discord\n{note}")));
      }
      actions.push((
         Action::Repair,
         "Repair Pandacord\nChecks the shortcuts and the plugin runtime"
            .to_owned(),
      ));
      if !self.stock.is_empty() {
         actions.push((
            Action::SwitchToStock,
            format!(
               "Switch to standard Discord\nCloses Discord Phoenix and starts {}. Nothing is removed",
               self.stock[0]
            ),
         ));
      }
      actions.push((
         Action::OpenData,
         "Open the plugins and settings folder\nWhere plugins, themes and their settings are kept"
            .to_owned(),
      ));
      actions.push((
         Action::Uninstall,
         "Uninstall Pandacord".to_owned(),
      ));
      actions
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   fn state() -> State {
      State {
         app:             PathBuf::from(r"C:\Phoenix\app"),
         runtime:         Some("2026.12.15".to_owned()),
         phoenix:         Some("2.0.101".to_owned()),
         phoenix_running: false,
         inside:          Inside::Off,
         stock:           Vec::new(),
      }
   }

   #[test]
   fn the_status_says_what_is_installed() {
      assert_eq!(
         state().status(),
         "Discord 2.0.101\nPlugin runtime 2026.12.15\nC:\\Phoenix\\app"
      );
   }

   #[test]
   fn the_status_names_what_is_missing_or_running() {
      let mut missing = state();
      missing.runtime = None;
      missing.phoenix = None;
      let text = missing.status();
      assert!(text.contains("Discord Phoenix isn't installed yet"));
      assert!(text.contains("Plugin runtime missing"));

      let mut running = state();
      running.phoenix_running = true;
      assert!(running.status().contains("Discord 2.0.101, open now"));
   }

   #[test]
   fn offers_the_switch_only_when_a_standard_discord_exists() {
      let kinds = |state: &State| -> Vec<Action> {
         state.actions().into_iter().map(|(action, _)| action).collect()
      };
      assert!(!kinds(&state()).contains(&Action::SwitchToStock));
      let mut with_stock = state();
      with_stock.stock = vec!["Discord PTB"];
      assert!(kinds(&with_stock).contains(&Action::SwitchToStock));
      let link = &with_stock.actions().into_iter().find(|(action, _)| *action == Action::SwitchToStock);
      assert!(link.as_ref().is_some_and(|(_, text)| {
         text.starts_with("Switch to standard Discord\n") && text.contains("starts Discord PTB")
      }));
      assert_eq!(kinds(&with_stock).first(), Some(&Action::Start));
      assert_eq!(kinds(&with_stock).last(), Some(&Action::Uninstall));
   }

   #[test]
   fn the_install_link_depends_on_whether_phoenix_is_there() {
      let installed = state().actions();
      assert!(installed[2].1.starts_with("Replace Discord Phoenix"));
      let mut fresh = state();
      fresh.phoenix = None;
      assert!(fresh.actions()[2].1.starts_with("Install Discord Phoenix"));
      // Every line of the list is a title and a note.
      let list = &installed[1..installed.len() - 1];
      assert!(list.iter().all(|(_, label)| label.contains('\n')));
   }

   #[test]
   fn offers_to_load_inside_a_stable_discord() {
      let offered = |inside| {
         let state = State { inside, ..state() };
         state.actions().into_iter().find_map(|(action, _)| match action {
            Action::Inside(turn) => Some(turn),
            _ => None,
         })
      };
      assert_eq!(offered(Inside::Unavailable), None);
      assert_eq!(offered(Inside::Off), Some(true));
      assert_eq!(offered(Inside::On), Some(false));
      assert_eq!(offered(Inside::Waiting), Some(false));
   }
}
