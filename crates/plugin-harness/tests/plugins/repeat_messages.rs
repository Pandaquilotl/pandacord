use plugin_harness::{
   Api,
   Message,
   scenario,
};
use serde_json::json;

scenario!(sends_the_text_again, |app| {
   app.answer("POST", "/channels/1/messages", 200, &json!({}));
   let row = app.row("Repeat");
   assert!(!row.shown_on(&Message::new(11)));
   row.press(&Message::new(10).saying("again"));

   assert_eq!(app.requests(), [Api::SendMessage {
      channel: 1,
      content: "again".to_owned(),
   }]);
});
