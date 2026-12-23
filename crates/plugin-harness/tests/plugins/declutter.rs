use plugin_harness::scenario;

scenario!(hides_what_is_switched_on, |app| {
   assert_eq!(app.hidden().len(), 4);
   app.setting("shop").switch(false);

   let hidden = app.hidden();
   assert!(!hidden.contains(&"dm.shop".to_owned()), "{hidden:?}");
   assert_eq!(hidden.len(), 3);
});
