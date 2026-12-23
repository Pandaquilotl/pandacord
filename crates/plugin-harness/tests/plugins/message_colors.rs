use phoenix_runtime::Decoration;
use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(shows_a_sample_of_a_color, |app| {
   app.cache("messages", &[1, 10], &Message::new(10).saying("try #f80"));
   app.cache("messages", &[1, 11], &Message::new(11).saying("issue #123"));

   assert_eq!(app.drawn(Decoration::MessageContent, 10), ["■■■ #FF8800"]);
   assert!(app.drawn(Decoration::MessageContent, 11).is_empty());
   app.gateway(Event::MessageUpdate, &Message::new(10).saying("no"));
   assert!(app.drawn(Decoration::MessageContent, 10).is_empty());
});
