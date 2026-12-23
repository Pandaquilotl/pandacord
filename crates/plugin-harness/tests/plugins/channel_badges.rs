use phoenix_runtime::Decoration;
use plugin_harness::scenario;
use serde_json::json;

scenario!(marks_the_kinds_picked, |app| {
   app.cache(
      "channels",
      &[70, 80],
      &json!({
         "id": "80", "type": 5, "nsfw": true, "rate_limit_per_user": 5,
         "permission_overwrites": [{ "id": "70", "deny": "1024", "allow": "0" }],
      }),
   );
   app.restart();
   assert_eq!(app.drawn(Decoration::ChannelEnd, 80), ["PRIVATE 18+"]);

   app.setting("which").check(&["SLOW", "NEWS"]);
   assert_eq!(app.drawn(Decoration::ChannelEnd, 80), ["SLOW NEWS"]);
});
