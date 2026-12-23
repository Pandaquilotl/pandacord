use phoenix_runtime::Decoration;
use plugin_harness::scenario;
use serde_json::json;

scenario!(ranks_by_how_long_you_are_friends, |app| {
   app.answer(
      "GET",
      "/users/@me/relationships",
      200,
      &json!([
         { "id": "5", "type": 1, "since": "2016-01-01T00:00:00.000000+00:00" },
         { "id": "6", "type": 2, "since": "2016-01-01T00:00:00.000000+00:00" },
      ]),
   );
   app.restart();

   assert_eq!(app.drawn(Decoration::MemberName, 5), ["Bestie"]);
   assert!(app.drawn(Decoration::MemberName, 6).is_empty());
});
