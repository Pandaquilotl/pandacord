use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(describes_the_link, |app| {
   let link = "magnet:?xt=urn:btih:a&dn=Red+Panda%21&xl=1536&tr=x&tr=y";
   app.cache("messages", &[1, 10], &Message::new(10).saying(link));

   assert_eq!(app.drawn(Decoration::MessageContent, 10), [
      "Magnet link: Red Panda!, 1.5 KB, 2 trackers",
   ]);
});
