use phoenix_runtime::Look;
use plugin_harness::scenario;

scenario!(colors_the_app, |app| {
   app.setting("color").text("#ff8800");

   assert!(
      matches!(&app.looks()[..], [Look::ThemeCss(css)] if css.contains("--bg-primary: #ff8800"))
   );
});

scenario!(asks_for_a_color_it_can_read, |app| {
   app.setting("color").text("orange");

   assert_eq!(
      app.toasts(),
      ["Write the color as six digits, like #313338"]
   );
});
