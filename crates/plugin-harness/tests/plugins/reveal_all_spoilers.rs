use plugin_harness::{
   Message,
   scenario,
};

scenario!(shows_the_text_without_bars, |app| {
   let message = Message::new(10).saying("it was ||the|| ||butler||");
   let row = app.row("Reveal Spoilers");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).saying("a | b")));
   row.press(&message);

   assert!(app.page().texts().contains(&"it was the butler"));
});
