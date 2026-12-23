use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(lists_only_the_hidden_ones, |app| {
   let me = app.me();
   app.cache(
      "guilds",
      &[70],
      &json!({
         "properties": { "owner_id": "9" },
         "roles": [{ "id": "70", "permissions": "1024" }],
      }),
   );
   app.cache("members", &[70, me], &json!({ "roles": [] }));
   app.cache(
      "channels",
      &[70, 80],
      &json!({ "id": "80", "type": 0, "name": "open" }),
   );
   app.cache(
      "channels",
      &[70, 81],
      &json!({
         "id": "81", "type": 2, "name": "staff",
         "permission_overwrites": [{ "id": "70", "allow": "0", "deny": "1024" }],
      }),
   );
   app.cache("channel_topics", &[70, 81], &"Do not enter");
   app.menu(MenuTarget::Guild, "Hidden Channels").press(70);

   let page = app.page();
   assert_eq!(page.title(), "1 hidden channel");
   let text = page.texts().join("\n");
   assert!(
      text.contains("voice #staff") && text.contains("Do not enter"),
      "{text}"
   );
   assert!(!text.contains("open"), "{text}");
});
