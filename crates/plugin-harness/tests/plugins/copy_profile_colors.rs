use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(copies_both_colors, |app| {
   app.answer(
      "GET",
      "/users/5/profile",
      200,
      &json!({
         "user_profile": { "theme_colors": [0xFF_8800, 0x00_00FF] },
      }),
   );
   app.menu(MenuTarget::User, "Copy Profile Colors").press(5);

   assert_eq!(app.copied(), ["#ff8800, #0000ff"]);
});
