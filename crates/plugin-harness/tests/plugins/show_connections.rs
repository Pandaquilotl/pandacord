use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_and_opens_accounts, |app| {
   app.answer(
      "GET",
      "/users/5/profile",
      200,
      &json!({ "connected_accounts": [
      { "type": "github", "name": "po", "id": "1", "verified": true },
      { "type": "mystery", "name": "bao", "id": "2" },
   ] }),
   );

   let page = app.tab(5);
   assert_eq!(page.texts(), ["po", "github, verified", "bao", "mystery"]);
   assert_eq!(page.buttons(), ["Open", "Copy", "Copy"]);
   page.press(0);
   page.press(2);
   assert_eq!(app.opened(), ["https://github.com/po"]);
   assert_eq!(app.copied(), ["bao"]);
});
