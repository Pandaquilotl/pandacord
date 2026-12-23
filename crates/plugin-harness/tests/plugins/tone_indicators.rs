use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(explains_each_tag_once, |app| {
   app.cache(
      "messages",
      &[1, 10],
      &Message::new(10).saying("sure /srs, really /SRS /nm"),
   );
   app.cache(
      "messages",
      &[1, 11],
      &Message::new(11).saying("and/or /usr"),
   );

   assert_eq!(app.drawn(Decoration::MessageContent, 10), [
      "/srs: serious, /nm: not mad"
   ]);
   assert!(app.drawn(Decoration::MessageContent, 11).is_empty());
});
