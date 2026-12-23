use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_reviews_without_notices, |app| {
   app.web("https://manti.vendicated.dev/api/reviewdb/users/5/reviews", 200, &json!({
      "reviewCount": 1,
      "reviews": [
         { "type": 3, "comment": "notice", "sender": { "username": "db" } },
         { "type": 0, "comment": "nice", "timestamp": 1_700_000_000, "sender": { "username": "po" } },
      ],
   }));

   let page = app.tab(5);
   let texts = page.texts();
   assert_eq!(texts[0], "1 reviews");
   assert!(
      texts.contains(&"nice") && !texts.contains(&"notice"),
      "{texts:?}"
   );
});
