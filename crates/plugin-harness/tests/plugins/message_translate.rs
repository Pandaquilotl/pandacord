use phoenix_runtime::{
   Decoration,
   MountSlot,
};
use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(translates_a_channel_once_switched_on, |app| {
   let channel = app.dm().open();
   app.web(
      "https://translate.googleapis.com/",
      200,
      &json!([[["hello", "hallo"]], null, "de"]),
   );
   let hallo = |id| Message::new(id).in_channel(channel.id()).saying("hallo");
   app.gateway(Event::MessageCreate, &hallo(10));
   app.button(MountSlot::ComposerActions).press();
   app.gateway(Event::MessageCreate, &hallo(11));

   assert_eq!(app.toasts(), ["New messages here get translated"]);
   assert!(app.drawn(Decoration::MessageContent, 10).is_empty());
   assert_eq!(app.drawn(Decoration::MessageContent, 11), [
      "hello (from de)"
   ]);
});
