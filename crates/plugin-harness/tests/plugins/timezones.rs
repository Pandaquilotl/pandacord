use phoenix_runtime::Decoration;
use plugin_harness::scenario;

scenario!(shows_the_time_somewhere_else, |app| {
   assert!(app.drawn(Decoration::AuthorName, 5).is_empty());
   let page = app.tab(5);
   page.type_text(0, "UTC+5:30");
   page.press(0);

   let clock = app.drawn(Decoration::AuthorName, 5);
   assert_eq!(clock[0].len(), 5, "{clock:?}");
   let page = app.page();
   assert!(
      page.texts()[0].ends_with("for them (UTC+5:30)."),
      "{:?}",
      page.texts()
   );
   assert_eq!(page.buttons(), ["Save", "Remove time zone"]);
   page.press(1);
   assert!(app.drawn(Decoration::AuthorName, 5).is_empty());
});

scenario!(refuses_what_is_no_zone, |app| {
   let page = app.tab(5);
   page.type_text(0, "Berlin");
   page.press(0);

   assert_eq!(app.toasts(), ["Write it like UTC+2, -5 or +5:30"]);
});
