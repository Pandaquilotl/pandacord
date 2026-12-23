use phoenix_runtime::Decoration;
use plugin_harness::scenario;

scenario!(tags_someone_and_takes_it_off, |app| {
   let page = app.tab(5);
   page.type_text(0, " work ");
   page.press(0);
   assert_eq!(app.drawn(Decoration::MemberName, 5), ["work"]);
   drop(app.command("tagged", "WORK"));
   assert_eq!(app.toasts(), ["<@5>: work"]);

   app.restart();
   assert_eq!(app.drawn(Decoration::MemberName, 5), ["work"]);
   let page = app.tab(5);
   assert_eq!(page.buttons(), ["Save", "work"]);
   page.press(1);
   assert!(app.drawn(Decoration::MemberName, 5).is_empty());
});
