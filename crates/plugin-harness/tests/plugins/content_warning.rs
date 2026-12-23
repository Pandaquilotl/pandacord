use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(covers_a_message_with_a_listed_word, |app| {
   app.setting("words").text("spider\nsnake");

   let covered = app.receive(
      Event::MessageCreate,
      &Message::new(10).saying("a ||big|| Spider"),
   );
   assert_eq!(
      covered.expect("it still shows").content(),
      "||a big Spider||"
   );
   let plain = app.receive(Event::MessageCreate, &Message::new(11).saying("a dog"));
   assert_eq!(plain.expect("it still shows").content(), "a dog");
});
