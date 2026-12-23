use plugin_harness::scenario;

scenario!(fixes_words_outside_code, |app| {
   assert_eq!(
      app.send("i dont know `i dont` IM sure").as_deref(),
      Some("I don't know `i dont` I'M sure")
   );
   app.setting("period").switch(true);
   assert_eq!(app.send("fine").as_deref(), Some("fine."));
});
