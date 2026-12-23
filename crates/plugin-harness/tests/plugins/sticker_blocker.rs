use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

fn sticker(id: u64) -> Message {
   Message::new(id).with(
      "sticker_items",
      json!([{ "id": "7", "name": "Wave", "format_type": 1 }]),
   )
}

scenario!(blocks_a_sticker_and_lets_it_back, |app| {
   let content = |id| {
      let shown = app
         .receive(Event::MessageCreate, &sticker(id))
         .expect("it still shows");
      shown.content().to_owned()
   };
   let row = app.row("Block Sticker");
   assert!(row.shown_on(&sticker(10)));
   assert!(!row.shown_on(&Message::new(11)));
   assert_eq!(content(12), "");
   row.press(&sticker(10));
   assert_eq!(content(13), "*(blocked sticker)*");
   app.restart();
   assert_eq!(content(14), "*(blocked sticker)*");

   app.pick(0);
   app.setting("list").press();
   assert_eq!(app.toasts(), ["Unblocked Wave"]);
   assert_eq!(content(15), "");
});
