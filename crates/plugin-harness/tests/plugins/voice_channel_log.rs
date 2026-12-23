use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(writes_down_who_comes_and_goes, |app| {
   let voice = |channel: Option<&str>| {
      app.dispatch(
         "VOICE_STATE_UPDATE",
         &json!({
            "user_id": "5", "guild_id": "70", "channel_id": channel, "session_id": "x",
            "member": { "nick": "Po" },
         }),
      )
   };
   voice(Some("80"));
   voice(Some("81"));
   voice(None);
   let row = app.menu(MenuTarget::Channel, "Voice Log");
   assert!(row.shown_on(81));
   assert!(!row.shown_on(82));
   row.press(81);

   let page = app.page();
   let text = page.texts().join("\n");
   let lines = text
      .lines()
      .map(|line| line.split_once("  ").map_or(line, |(_, what)| what));
   assert_eq!(lines.collect::<Vec<_>>(), [
      "Po left",
      "Po joined from another channel"
   ]);
});
