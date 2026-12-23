use plugin_harness::{
   Message,
   scenario,
};

scenario!(shows_and_copies_the_text, |app| {
   let message = Message::new(10).saying("look: aGVsbG8gd29ybGQ=");
   let row = app.row("Decode Base64");
   assert!(row.shown_on(&message));
   row.press(&message);

   let page = app.page();
   assert_eq!(page.title(), "Decoded Base64");
   assert!(page.texts().contains(&"hello world"));
   page.press(0);
   assert_eq!(app.copied(), ["hello world"]);
});

scenario!(leaves_plain_words_alone, |app| {
   assert!(
      !app
         .row("Decode Base64")
         .shown_on(&Message::new(10).saying("international plan"))
   );
});
