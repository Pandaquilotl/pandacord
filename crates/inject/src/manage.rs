//! The text and choices of the installer window (`--manage`): what is
//! installed, and the actions that make sense for it. The window and what each
//! action does are in `main.rs`.

use std::path::PathBuf;

/// What Pandacord found on this PC.
pub struct State {
   pub home:            PathBuf,
   /// The Discord Phoenix folder Pandacord starts.
   pub app:             PathBuf,
   /// The runtime in `home`: its version and size, when `phoenix.dll` is there.
   pub runtime:         Option<(Option<String>, u64)>,
   /// Phoenix's version, when it is installed.
   pub phoenix:         Option<String>,
   pub phoenix_running: bool,
   /// Names of the standard Discord installs found.
   pub stock:           Vec<&'static str>,
}

/// One thing the window can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
   Start,
   InstallDiscord,
   Repair,
   SwitchToStock,
   OpenData,
   Uninstall,
}

impl State {
   /// The lines under the window's heading.
   #[must_use]
   pub fn status(&self) -> String {
      let runtime = match &self.runtime {
         Some((version, bytes)) => {
            let size = bytes.div_ceil(1 << 20);
            version.as_deref().map_or_else(
               || format!("Plugin runtime: installed ({size} MB)"),
               |version| format!("Plugin runtime: {version} ({size} MB)"),
            )
         },
         None => "Plugin runtime: missing, so Discord starts without plugins".to_owned(),
      };
      let phoenix = match (&self.phoenix, self.phoenix_running) {
         (Some(version), true) => format!("Discord Phoenix: {version}, running"),
         (Some(version), false) => format!("Discord Phoenix: {version}"),
         (None, _) => "Discord Phoenix: not installed".to_owned(),
      };
      let stock = if self.stock.is_empty() {
         "Standard Discord: none found".to_owned()
      } else {
         format!("Standard Discord: {}", self.stock.join(", "))
      };
      format!(
         "{phoenix}\n{runtime}\n{stock}\n\nPandacord: {}\nDiscord Phoenix: {}",
         self.home.display(),
         self.app.display()
      )
   }

   /// The actions to offer, each with the command link's text: a title, then
   /// a line saying what it does.
   #[must_use]
   pub fn actions(&self) -> Vec<(Action, String)> {
      let mut actions = vec![(
         Action::Start,
         "Start Discord with Pandacord\nOpens Discord Phoenix with your plugins and themes".to_owned(),
      )];
      actions.push((
         Action::InstallDiscord,
         if self.phoenix.is_some() {
            "Replace Discord Phoenix\nPick another build. Your login and settings stay"
         } else {
            "Install Discord Phoenix\nDownloads the build you pick from Discord's servers"
         }
         .to_owned(),
      ));
      actions.push((
         Action::Repair,
         "Repair Pandacord\nPuts back missing shortcuts and checks that the plugin runtime is there"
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
         "Uninstall Pandacord\nRemoves the launcher, the runtime and the shortcuts. Discord itself stays"
            .to_owned(),
      ));
      actions
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   fn state() -> State {
      State {
         home:            PathBuf::from(r"C:\Pandacord"),
         app:             PathBuf::from(r"C:\Phoenix\app"),
         runtime:         Some((Some("2026.12.15".to_owned()), 31_148_032)),
         phoenix:         Some("2.0.101".to_owned()),
         phoenix_running: false,
         stock:           Vec::new(),
      }
   }

   #[test]
   fn the_status_says_what_is_installed() {
      let text = state().status();
      assert!(text.contains("Discord Phoenix: 2.0.101\n"));
      assert!(text.contains("Plugin runtime: 2026.12.15 (30 MB)"));
      assert!(text.contains("Standard Discord: none found"));
      assert!(text.contains(r"C:\Pandacord"));
   }

   #[test]
   fn the_status_names_what_is_missing_or_running() {
      let mut missing = state();
      missing.runtime = None;
      missing.phoenix = None;
      missing.stock = vec!["Discord", "Discord Canary"];
      let text = missing.status();
      assert!(text.contains("Discord Phoenix: not installed"));
      assert!(text.contains("missing, so Discord starts without plugins"));
      assert!(text.contains("Standard Discord: Discord, Discord Canary"));

      let mut running = state();
      running.phoenix_running = true;
      assert!(running.status().contains("Discord Phoenix: 2.0.101, running"));

      let mut unversioned = state();
      unversioned.runtime = Some((None, 1));
      assert!(unversioned.status().contains("Plugin runtime: installed (1 MB)"));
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
      assert!(installed[1].1.starts_with("Replace Discord Phoenix"));
      let mut fresh = state();
      fresh.phoenix = None;
      assert!(fresh.actions()[1].1.starts_with("Install Discord Phoenix"));
      // Every link is a title and a note, which the dialog splits at the newline.
      assert!(installed.iter().all(|(_, label)| label.contains('\n')));
   }
}
