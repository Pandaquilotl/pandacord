use phoenix_runtime::Look;
use plugin_harness::scenario;

scenario!(switches_by_part_of_a_name, |app| {
   app.theme("Bamboo");
   app.theme("Night");
   drop(app.command("theme", "nig"));

   assert!(matches!(&app.looks()[..], [Look::ThemeFile(file)] if file == "Night.css"));
   assert_eq!(app.toasts(), ["Theme: Night"]);
   drop(app.command("theme", "sand"));
   assert_eq!(
      app.toasts().last().map(String::as_str),
      Some("You have no theme with that name.")
   );
});

scenario!(picks_from_the_list, |app| {
   app.theme("Bamboo");
   app.pick(1);
   drop(app.command("theme", ""));

   assert!(matches!(&app.looks()[..], [Look::ThemeFile(file)] if file == "Bamboo.css"));
   app.pick(0);
   drop(app.command("theme", ""));
   assert!(app.looks().is_empty());
});
