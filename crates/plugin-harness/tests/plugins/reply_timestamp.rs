use phoenix_runtime::Decoration;
use plugin_harness::scenario;
use serde_json::json;

scenario!(dates_the_message_a_reply_is_to, |app| {
   app.cache(
      "messages",
      &[1, 1 << 62],
      &json!({
         "id": (1_u64 << 62).to_string(), "channel_id": "1", "type": 19,
         "author": { "id": "2" }, "message_reference": { "message_id": "175928847299117063" },
      }),
   );

   let drawn = app.drawn(Decoration::MessageHeader, 1 << 62);
   assert!(drawn[0].starts_with("replying to 2016-04-30 "), "{drawn:?}");
});
