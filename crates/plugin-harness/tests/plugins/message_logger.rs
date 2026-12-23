use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(shows_what_an_edit_changed, |app| {
   app.gateway(Event::MessageCreate, &Message::new(10).saying("one\ntwo"));
   let edited = app.receive(Event::MessageUpdate, &Message::new(10).saying("three"));

   assert_eq!(
      edited.expect("it shows").content(),
      "three\n> edited, was: one\n> two"
   );
});

scenario!(keeps_a_deleted_message, |app| {
   app.gateway(Event::MessageCreate, &Message::new(10).saying("oops"));

   assert!(
      app.receive(Event::MessageDelete, &Message::new(10))
         .is_none()
   );
   assert_eq!(app.made_up()[0]["content"], "oops\n> deleted");
});

scenario!(lets_my_own_deletes_through, |app| {
   app.gateway(
      Event::MessageCreate,
      &Message::new(10).by(app.me()).saying("oops"),
   );

   assert!(
      app.receive(Event::MessageDelete, &Message::new(10))
         .is_some()
   );
});
