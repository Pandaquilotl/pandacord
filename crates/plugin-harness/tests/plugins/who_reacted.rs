use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(lists_everyone, |app| {
   app.answer(
      "GET",
      "/channels/1/messages/10/reactions/po%3A7",
      200,
      &json!([
         { "id": "5", "username": "bao", "global_name": "Bao" },
      ]),
   );
   let message = Message::new(10).with(
      "reactions",
      json!([
         { "emoji": { "id": "7", "name": "po" }, "count": 3 },
      ]),
   );
   let row = app.row("Who Reacted");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11)));
   row.press(&message);

   assert_eq!(app.page().texts().join("\n"), ":po: (3)\nBao, and 2 more");
});
