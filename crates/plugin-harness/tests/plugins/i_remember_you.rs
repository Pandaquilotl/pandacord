use plugin_harness::scenario;
use serde_json::json;

scenario!(remembers_someone_who_is_gone, |app| {
   let friend = app.user();
   let stranger = app.user();
   app.cache(
      "relationships",
      &[friend.id()],
      &json!({ "id": friend.id().to_string(), "type": 1 }),
   );
   app.cache(
      "channels",
      &[0, 9],
      &json!({
         "id": "9", "type": 1, "recipient_ids": [stranger.id().to_string()],
      }),
   );
   drop(app.command("remembered", ""));

   let page = app.page();
   assert_eq!(page.title(), "2 people");
   let text = page.texts().join("\n");
   let (friends, others) = text.split_once("Not friends").expect("both parts");
   assert!(
      friends.contains(&friend.username()) && others.contains(&stranger.username()),
      "{text}"
   );
});
