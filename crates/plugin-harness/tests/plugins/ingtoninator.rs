use plugin_harness::scenario;

scenario!(changes_one_word_when_on, |app| {
   assert_eq!(app.send("hello").as_deref(), Some("hello"));
   app.setting("on").switch(true);

   assert_eq!(app.send("hello").as_deref(), Some("helloington"));
   assert_eq!(app.send("OK PANDA").as_deref(), Some("OK PANDAINGTON"));
   assert_eq!(app.send("`code here`").as_deref(), Some("`code here`"));
});
