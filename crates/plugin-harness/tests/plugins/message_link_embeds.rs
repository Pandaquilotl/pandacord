use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(previews_a_cached_message, |app| {
   app.cache(
      "messages",
      &[8, 20],
      &Message::new(20).in_channel(8).saying("the\nplan"),
   );
   let link = Message::new(10).saying("see https://discord.com/channels/70/8/20");
   app.cache("messages", &[1, 10], &link);

   assert_eq!(app.drawn(Decoration::MessageContentMarkup, 10), [
      "> **someone**\n> the\n> plan"
   ]);
});

scenario!(loads_the_others, |app| {
   app.answer(
      "GET",
      "/channels/8/messages?limit=1&around=20",
      200,
      &json!([{
         "id": "20", "content": "", "author": { "username": "po" }, "attachments": [{}],
      }]),
   );
   app.cache(
      "messages",
      &[1, 10],
      &Message::new(10).saying("https://discord.com/channels/@me/8/20"),
   );

   assert_eq!(app.drawn(Decoration::MessageContentMarkup, 10), [
      "> **po**\n> (1 file)"
   ]);
});
