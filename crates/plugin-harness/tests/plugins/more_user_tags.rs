use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(marks_owners_and_moderators, |app| {
   app.cache(
      "guilds",
      &[70],
      &json!({
         "properties": { "owner_id": "2" },
         "roles": [{ "id": "71", "permissions": "2" }],
      }),
   );
   app.cache("channels", &[70, 80], &json!({ "id": "80", "type": 0 }));
   app.cache("members", &[70, 3], &json!({ "roles": ["71"] }));
   for (id, user) in [(10, 2), (11, 3), (12, 4)] {
      app.cache(
         "messages",
         &[80, id],
         &Message::new(id).in_channel(80).by(user),
      );
   }

   assert_eq!(app.drawn(Decoration::MessageHeader, 10), ["OWNER"]);
   assert_eq!(app.drawn(Decoration::MessageHeader, 11), ["MOD"]);
   assert!(app.drawn(Decoration::MessageHeader, 12).is_empty());
});
