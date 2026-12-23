use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(goes_to_the_reply, |app| {
   app.answer(
      "GET",
      "/channels/1/messages?after=10",
      200,
      &json!([
         { "id": "12", "content": "yes", "message_reference": { "message_id": "10" } },
         { "id": "11", "content": "no" },
      ]),
   );
   app.row("Find Replies").press(&Message::new(10));

   assert_eq!(app.opened(), ["discord://-/channels/@me/1/12"]);
});

scenario!(says_when_nobody_replied, |app| {
   app.answer("GET", "/channels/1/messages?after=10", 200, &json!([]));
   app.row("Find Replies").press(&Message::new(10));

   assert_eq!(app.toasts(), ["No replies found"]);
});
