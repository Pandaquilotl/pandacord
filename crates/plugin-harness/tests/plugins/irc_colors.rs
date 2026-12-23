use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(colors_everyone_the_same_way_each_time, |app| {
   for (id, user) in [(10, 2), (11, 3), (12, 2)] {
      app.cache("messages", &[1, id], &Message::new(id).by(user));
   }
   let tint = |id| app.decorations(Decoration::MessageContent, id)[0].tint;

   assert!(tint(10).is_some());
   assert_eq!(tint(10), tint(12));
   assert_ne!(tint(10), tint(11));
});
