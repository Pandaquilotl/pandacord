use plugin_harness::{
   Banner,
   Event,
   Message,
   scenario,
};

scenario!(tells_of_the_people_listed, |app| {
   app.setting("users").text("2");
   app.gateway(Event::MessageCreate, &Message::new(10).saying("hey"));
   app.gateway(Event::MessageCreate, &Message::new(11).by(3).saying("hey"));

   assert_eq!(app.banners(), [Banner {
      title: "someone sent a message".to_owned(),
      body:  "hey".to_owned(),
   }]);
});
