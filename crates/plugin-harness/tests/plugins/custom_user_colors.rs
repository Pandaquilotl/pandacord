use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(colors_what_someone_writes, |app| {
   app.cache("messages", &[1, 10], &Message::new(10).saying("hi"));
   let page = app.tab(2);
   page.type_text(0, "#FF8800");
   page.press(0);

   assert!(app.page().texts().contains(&"Their color is #ff8800."));
   let tints = || {
      let drawn = app.decorations(Decoration::MessageContent, 10);
      drawn
         .iter()
         .filter_map(|drawn| drawn.tint)
         .collect::<Vec<_>>()
   };
   assert_eq!(tints(), [0xFFFF_8800]);
   app.restart();
   assert_eq!(tints(), [0xFFFF_8800]);
});

scenario!(refuses_what_is_no_color, |app| {
   let page = app.tab(2);
   page.type_text(0, "orange");
   page.press(0);

   assert_eq!(app.toasts(), [
      "Write six digits from 0 to 9 and a to f, like #ff8800"
   ]);
});
