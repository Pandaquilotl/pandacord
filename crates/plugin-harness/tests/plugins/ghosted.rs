use std::time::{
   SystemTime,
   UNIX_EPOCH,
};

use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(lists_dms_waiting_for_an_answer, |app| {
   let sent = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("after 1970")
      .as_millis();
   let id = (u64::try_from(sent).expect("before the year 500 million") - 1_420_070_400_000) << 22;
   let dm = |channel: u64, last: u64| {
      app.cache(
         "channels",
         &[0, channel],
         &json!({
            "id": channel.to_string(), "type": 1, "last_message_id": last.to_string(),
         }),
      );
   };
   dm(8, id);
   dm(9, id + 1);
   app.cache("messages", &[8, id], &Message::new(id).in_channel(8));
   app.cache(
      "messages",
      &[9, id + 1],
      &Message::new(id + 1).in_channel(9).by(app.me()),
   );
   drop(app.command("ghosted", ""));

   let toasts = app.toasts();
   assert!(
      toasts[0].contains("<@2>") && toasts[0].contains("<#8>"),
      "{toasts:?}"
   );
   assert!(!toasts[0].contains("<#9>"), "{toasts:?}");
});
