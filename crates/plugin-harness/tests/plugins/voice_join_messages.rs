use plugin_harness::{
   Banner,
   scenario,
};
use serde_json::json;

scenario!(tells_when_a_friend_joins, |app| {
   let friend = app.user();
   app.cache(
      "relationships",
      &[friend.id()],
      &json!({ "id": friend.id().to_string(), "type": 1 }),
   );
   app.cache(
      "guilds",
      &[70],
      &json!({ "properties": { "name": "Panda Den" } }),
   );
   app.cache(
      "channels",
      &[70, 80],
      &json!({ "id": "80", "type": 2, "name": "Lounge" }),
   );
   for user in [friend.id(), friend.id() + 1] {
      app.dispatch(
         "VOICE_STATE_UPDATE",
         &json!({
            "user_id": user.to_string(), "guild_id": "70", "channel_id": "80", "session_id": "x",
         }),
      );
   }

   assert_eq!(app.banners(), [Banner {
      title: format!("{} is in voice", friend.username()),
      body:  "Lounge, Panda Den".to_owned(),
   }]);
});
