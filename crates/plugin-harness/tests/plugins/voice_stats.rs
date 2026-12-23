use std::time::Duration;

use plugin_harness::scenario;
use serde_json::json;

scenario!(counts_time_together, |app| {
   let other = app.user();
   for user in [app.me(), other.id()] {
      app.dispatch(
         "VOICE_STATE_UPDATE",
         &json!({
            "user_id": user.to_string(), "guild_id": "70", "channel_id": "80", "session_id": "x",
         }),
      );
   }
   app.elapse(Duration::from_millis(50));
   drop(app.command("voicestats", ""));

   assert_eq!(
      app.page().texts().join("\n"),
      format!("1. {}: 0m", other.username())
   );
});
