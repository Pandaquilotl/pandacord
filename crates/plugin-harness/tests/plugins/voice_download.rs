use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(opens_the_recording, |app| {
   let voice = Message::new(10)
      .file("voice.ogg")
      .with("flags", json!(1 << 13));
   let row = app.row("Download Voice Message");
   assert!(row.shown_on(&voice));
   assert!(!row.shown_on(&Message::new(11).file("song.ogg")));
   row.press(&voice);

   assert_eq!(app.opened(), [
      "https://cdn.discordapp.com/attachments/10/1/voice.ogg"
   ]);
});
