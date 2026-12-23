use plugin_harness::scenario;

scenario!(starts_with_a_capital, |app| {
   assert_eq!(app.send("hello. you").as_deref(), Some("Hello. you"));
   assert_eq!(app.send("`x` y").as_deref(), Some("`x` y"));
   app.setting("sentences").switch(true);
   assert_eq!(
      app.send("hello. you? ßa").as_deref(),
      Some("Hello. You? ßa")
   );
});
