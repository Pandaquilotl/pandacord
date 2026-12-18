//! Starts every plugin off for one start after two sessions in a row ended
//! badly, or when the tray asked for it. A session ends badly when Discord
//! crashes or is killed within [`STEADY`] of starting or its window stops
//! answering for [`HUNG_POLLS`] polls, which covers the freezes users kill.

use std::{
   path::{
      Path,
      PathBuf,
   },
   sync::OnceLock,
   time::{
      Duration,
      Instant,
   },
};

use crate::os::{
   DesktopOs as _,
   Os,
};

/// Sessions in a row that ended badly before plugins start off.
const LIMIT: u32 = 2;

/// How long a session must run before it counts as healthy.
const STEADY: Duration = Duration::from_secs(60);

/// How often the window is checked for a freeze. Windows reports a window as
/// hung once it stops answering for 5 seconds.
const POLL: Duration = Duration::from_secs(5);

/// Hung polls in a row that count as a freeze.
const HUNG_POLLS: u32 = 2;

/// Sessions in a row that ended badly, as the last one left it.
const STREAK_FILE: &str = "unclean-starts";

/// Left by the tray's restart without plugins.
const ASKED_FILE: &str = "safe-mode-next";

/// Why this start keeps plugins off.
#[derive(Clone, Copy)]
pub enum Reason {
   Asked,
   Unclean,
}

static HOME: OnceLock<PathBuf> = OnceLock::new();
static REASON: OnceLock<Reason> = OnceLock::new();
/// When this start began, to tell an early exit from a steady one.
static STARTED: OnceLock<Instant> = OnceLock::new();

/// Counts this start as a bad session until it proves healthy, and turns safe
/// mode on for the runtime when it should be. Runs before plugins load.
pub fn begin(home: &Path) {
   let _ = HOME.set(home.to_path_buf());
   let _ = STARTED.set(Instant::now());
   let asked = std::fs::remove_file(home.join(ASKED_FILE)).is_ok();
   let streak = std::fs::read_to_string(home.join(STREAK_FILE))
      .ok()
      .and_then(|text| text.trim().parse::<u32>().ok())
      .unwrap_or(0);
   let reason = if asked {
      Some(Reason::Asked)
   } else if streak >= LIMIT {
      Some(Reason::Unclean)
   } else {
      None
   };
   if let Some(reason) = reason {
      log::warn!("safe mode: plugins stay off this start ({streak} bad sessions in a row)");
      let _ = REASON.set(reason);
      phoenix_runtime::set_safe_mode(true);
   }
   write_streak(streak.saturating_add(1));
   // SAFETY: `clean_exit` takes no locks and only writes a file.
   unsafe { atexit(clean_exit) };
   let _ = std::thread::Builder::new()
      .name("pandacord-safe-mode".to_owned())
      .spawn(move || watch(streak));
}

/// Why plugins are off this start, if they are.
pub fn reason() -> Option<Reason> {
   REASON.get().copied()
}

/// Restarts Discord with every plugin off for the next start only.
pub fn restart_without_plugins() {
   let Some(home) = HOME.get() else {
      return;
   };
   if let Err(err) = std::fs::write(home.join(ASKED_FILE), "") {
      phoenix_ui_desktop::toast(&format!("Couldn't restart without plugins: {err}"));
      return;
   }
   if let Err(err) = crate::recovery::restart() {
      let _ = std::fs::remove_file(home.join(ASKED_FILE));
      phoenix_ui_desktop::toast(&format!("Couldn't restart without plugins: {err}"));
   }
}

/// Clears the streak once the session is steady, and counts it as bad again
/// while the window is frozen.
fn watch(streak: u32) {
   std::thread::sleep(STEADY);
   write_streak(0);
   let (mut hung, mut frozen) = (0, false);
   loop {
      std::thread::sleep(POLL);
      hung = if Os::hung() { hung + 1 } else { 0 };
      if hung >= HUNG_POLLS && !frozen {
         log::warn!("safe mode: Discord's window stopped answering");
         write_streak(streak.saturating_add(1));
         frozen = true;
      } else if hung == 0 && frozen {
         log::info!("safe mode: Discord's window answers again");
         write_streak(0);
         frozen = false;
      }
   }
}

fn write_streak(streak: u32) {
   let Some(home) = HOME.get() else {
      return;
   };
   if let Err(err) = std::fs::write(home.join(STREAK_FILE), streak.to_string()) {
      log::warn!("safe mode: {STREAK_FILE}: {err}");
   }
}

/// Clears the streak when the process exits on its own and [`ended_well`].
extern "C" fn clean_exit() {
   let ran = STARTED.get().map_or(Duration::ZERO, Instant::elapsed);
   if ended_well(ran, Os::exit_code()) {
      write_streak(0);
   }
}

/// Whether a session that exited on its own after `ran` was a good one. A
/// quit or a restart ends well however early, but a panic also leaves through
/// `exit`, with a failure code.
fn ended_well(ran: Duration, code: Option<u32>) -> bool {
   ran >= STEADY || code.is_none_or(|code| code == 0)
}

unsafe extern "C" {
   fn atexit(callback: extern "C" fn()) -> i32;
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn only_an_early_failure_stays_counted_as_bad() {
      let early = Duration::from_secs(5);
      // A Rust panic on the main thread exits with 101.
      assert!(!ended_well(early, Some(101)));
      // A quick quit, or Pandacord restarting Discord.
      assert!(ended_well(early, Some(0)));
      // No code to go by, so an exit of its own is taken as a good one.
      assert!(ended_well(early, None));
      assert!(ended_well(STEADY, Some(101)));
   }
}
