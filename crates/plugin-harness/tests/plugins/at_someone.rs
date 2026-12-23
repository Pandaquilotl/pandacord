use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(swaps_in_someone_who_talked_here, |app| {
   let channel = app.dm().open();
   app.gateway(
      Event::MessageCreate,
      &Message::new(10).in_channel(channel.id()),
   );

   assert_eq!(app.send("hi @someone").as_deref(), Some("hi <@2>"));
});

scenario!(says_when_nobody_talked, |app| {
   let _channel = app.dm().open();

   assert_eq!(app.send("hi @someone").as_deref(), Some("hi @someone"));
   assert_eq!(app.toasts(), ["Nobody else has talked here yet"]);
});
