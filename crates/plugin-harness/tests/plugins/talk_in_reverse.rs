use plugin_harness::scenario;

scenario!(turns_the_text_around, |app| {
   assert_eq!(app.send(" ab cd <@5> ").as_deref(), Some(" dc ba <@5> "));
   app.setting("words").switch(true);
   assert_eq!(
      app.send("one two  three").as_deref(),
      Some("three  two one")
   );
});
