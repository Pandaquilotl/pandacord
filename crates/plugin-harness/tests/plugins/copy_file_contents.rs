use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(copies_a_text_file, |app| {
   app.web(
      "https://cdn.discordapp.com/attachments/1/2/notes.txt",
      200,
      &"bamboo",
   );
   let message = Message::new(10).with(
      "attachments",
      json!([
         { "id": "2", "filename": "notes.txt", "size": 8, "url":
           "https://cdn.discordapp.com/attachments/1/2/notes.txt" },
         { "id": "3", "filename": "cat.png", "size": 8, "url": "https://cdn.discordapp.com/x.png" },
      ]),
   );
   let row = app.row("Copy File Contents");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).file("cat.png")));
   row.press(&message);

   assert_eq!(app.copied(), ["\"bamboo\""]);
});
