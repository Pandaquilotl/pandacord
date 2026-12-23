use phoenix_runtime::Decoration;
use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(counts_a_day_you_both_wrote, |app| {
   let friend = app.user().id();
   app.cache(
      "channels",
      &[0, 9],
      &json!({
         "id": "9", "type": 1, "recipient_ids": [friend.to_string()],
      }),
   );
   let dm = |id, user| {
      Message::new(id)
         .in_channel(9)
         .by(user)
         .with("channel_type", json!(1))
   };
   app.gateway(Event::MessageCreate, &dm(10, friend));
   app.gateway(Event::MessageCreate, &dm(11, app.me()));

   // One day is no streak yet.
   assert!(app.drawn(Decoration::MemberName, friend).is_empty());
});
