use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(hides_the_people_listed, |app| {
   app.setting("users").text("2, 7");

   assert!(
      app.receive(Event::MessageCreate, &Message::new(10))
         .is_none()
   );
   assert!(
      app.receive(Event::MessageCreate, &Message::new(11).by(3))
         .is_some()
   );
});
