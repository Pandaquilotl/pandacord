use plugin_harness::scenario;

scenario!(signs_a_message, |app| {
   assert_eq!(app.send("hi").as_deref(), Some("hi"));
   app.setting("signature").text("- po");

   assert_eq!(app.send("hi ").as_deref(), Some("hi\n- po"));
   assert_eq!(app.send("hi - po").as_deref(), Some("hi - po"));
   app.setting("newLine").switch(false);
   assert_eq!(app.send("hi").as_deref(), Some("hi - po"));
});
