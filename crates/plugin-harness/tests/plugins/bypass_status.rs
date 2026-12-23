use plugin_harness::{
   Banner,
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(tells_of_a_picked_persons_dm_on_do_not_disturb, |app| {
   app.setting("people").text("2");
   app.dispatch(
      "SESSIONS_REPLACE",
      &json!([{ "session_id": "all", "status": "dnd" }]),
   );
   app.gateway(Event::MessageCreate, &Message::new(10).saying("hey"));
   app.gateway(
      Event::MessageCreate,
      &Message::new(11).by(3).saying("not me"),
   );

   assert_eq!(app.banners(), [Banner {
      title: "someone".to_owned(),
      body:  "hey".to_owned(),
   }]);
});

scenario!(stays_quiet_while_online, |app| {
   app.setting("people").text("2");
   app.dispatch(
      "SESSIONS_REPLACE",
      &json!([{ "session_id": "all", "status": "online" }]),
   );
   app.gateway(Event::MessageCreate, &Message::new(10).saying("hey"));

   assert_eq!(app.banners(), []);
});
