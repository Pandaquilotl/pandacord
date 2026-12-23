use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(goes_to_their_last_message, |app| {
   app.answer(
      "GET",
      "/channels/1/messages/search?author_id=2",
      200,
      &json!({ "messages": [[
      { "id": "4", "channel_id": "1", "author": { "id": "3" } },
      { "id": "5", "channel_id": "1", "author": { "id": "2" } },
   ]] }),
   );
   app.row("Jump to Their Last Message")
      .press(&Message::new(10));

   assert_eq!(app.opened(), ["discord://-/channels/@me/1/5"]);
});
