use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(hides_and_shows_the_files, |app| {
   let message = Message::new(10).file("a.png");
   assert!(app.row("Hide Attachments").shown_on(&message));
   app.row("Hide Attachments").press(&message);
   assert_eq!(app.made_up()[0]["attachments"], json!([]));
   assert!(!app.row("Hide Attachments").shown_on(&message));

   app.row("Show Attachments").press(&message);
   assert_eq!(app.made_up()[0]["attachments"][0]["filename"], "a.png");
   assert!(!app.row("Show Attachments").shown_on(&message));
});
