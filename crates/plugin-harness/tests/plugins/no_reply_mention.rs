use plugin_harness::{
   Draft,
   scenario,
};

scenario!(stops_a_reply_from_pinging, |app| {
   let sent = app
      .post(Draft::new("on it").replying_to(900))
      .expect("the reply is sent");

   assert!(!sent.pings_reply());
   assert_eq!(sent.content(), "on it");
});

scenario!(leaves_the_people_a_reply_names_to_be_pinged, |app| {
   let sent = app
      .post(
         Draft::new("on it <@42>")
            .replying_to(900)
            .pinging_by_default(),
      )
      .expect("the reply is sent");

   assert!(!sent.pings_reply());
   assert!(sent.pings_mentioned());
});
