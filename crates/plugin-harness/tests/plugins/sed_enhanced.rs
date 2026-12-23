use std::time::Duration;

use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(edits_my_last_message, |app| {
   let channel = app.dm().open();
   app.answer(
      "PATCH",
      &format!("/channels/{}/messages/10", channel.id()),
      200,
      &json!({}),
   );
   let mine = Message::new(10)
      .by(app.me())
      .in_channel(channel.id())
      .saying("teh panda");
   app.gateway(Event::MessageCreate, &mine);
   app.gateway(
      Event::MessageCreate,
      &Message::new(11).in_channel(channel.id()).saying("teh"),
   );

   assert_eq!(app.send("s/teh/the/"), None);
   app.elapse(Duration::from_millis(100));
   assert_eq!(app.requests().len(), 1);
   assert!(app.toasts().is_empty());
});

scenario!(says_why_it_cannot, |app| {
   let channel = app.dm().open();
   assert_eq!(app.send("s/a/b/"), None);
   let mine = Message::new(10)
      .by(app.me())
      .in_channel(channel.id())
      .saying("x");
   app.gateway(Event::MessageCreate, &mine);
   assert_eq!(app.send("s/(/b/"), None);
   assert_eq!(app.send("s/a/b/"), None);

   assert_eq!(app.toasts(), [
      "No message of yours in this channel to fix yet",
      "That is not a valid pattern",
      "Nothing in your last message matched",
   ]);
});
