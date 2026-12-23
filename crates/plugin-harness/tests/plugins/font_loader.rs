use phoenix_runtime::Look;
use plugin_harness::scenario;

scenario!(lists_fonts_and_sets_one, |app| {
   app.setting("list").press();
   assert_eq!(app.page().title(), "Installed fonts");
   let fonts = app.page().texts().join("\n");
   let font = fonts.lines().next().expect("a font").to_owned();
   app.setting("main").text(&font.to_lowercase());

   assert!(matches!(&app.looks()[..], [Look::Fonts { main, .. }] if *main == font));
   app.setting("main").text("");
   assert!(app.looks().is_empty());
});

scenario!(says_when_a_font_is_missing, |app| {
   app.setting("mono").text("Panda Sans");

   assert_eq!(app.toasts(), ["You have no font named Panda Sans"]);
});
