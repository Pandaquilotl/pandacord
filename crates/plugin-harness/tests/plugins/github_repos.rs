use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_the_repositories_by_stars, |app| {
   app.answer(
      "GET",
      "/users/5/profile",
      200,
      &json!({
         "connected_accounts": [{ "type": "github", "name": "po", "id": "1" }],
      }),
   );
   app.web(
      "https://api.github.com/users/po/repos",
      200,
      &json!([
         { "name": "small", "stargazers_count": 1, "html_url": "https://github.com/po/small" },
         { "name": "copy", "fork": true, "html_url": "https://github.com/po/copy" },
         { "name": "big", "stargazers_count": 9, "language": "Rust", "description": "Bamboo",
           "html_url": "https://github.com/po/big" },
      ]),
   );

   let page = app.tab(5);
   assert_eq!(page.texts(), [
      "big",
      "Rust, 9 stars",
      "Bamboo",
      "small",
      "1 stars"
   ]);
   page.press(0);
   assert_eq!(app.opened(), ["https://github.com/po/big"]);
});
