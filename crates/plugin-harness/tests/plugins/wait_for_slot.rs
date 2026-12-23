use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(tells_when_someone_leaves, |app| {
   app.cache(
      "channels",
      &[70, 80],
      &json!({
         "id": "80", "type": 2, "name": "Lounge", "user_limit": 1,
      }),
   );
   app.restart();
   let voice = |channel: Option<&str>| {
      app.dispatch(
         "VOICE_STATE_UPDATE",
         &json!({
            "user_id": "5", "guild_id": "70", "channel_id": channel, "session_id": "x",
         }),
      )
   };
   voice(Some("80"));
   let wait = app.menu(MenuTarget::Channel, "Tell Me When There Is Room");
   assert!(wait.shown_on(80));
   assert!(!wait.shown_on(81));
   wait.press(80);
   assert!(
      app.menu(MenuTarget::Channel, "Stop Waiting for Room")
         .shown_on(80)
   );
   voice(None);

   assert_eq!(app.banners()[0].title, "Lounge has room");
   assert!(wait.shown_on(80));
});
