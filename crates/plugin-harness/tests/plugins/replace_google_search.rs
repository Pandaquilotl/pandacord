use plugin_harness::{
   Message,
   scenario,
};

scenario!(searches_with_the_picked_engine, |app| {
   app.row("Search Text")
      .press_row(5, &Message::new(10).saying("red panda"));

   assert_eq!(app.opened(), [
      "https://en.wikipedia.org/w/index.php?search=red%20panda"
   ]);
});
