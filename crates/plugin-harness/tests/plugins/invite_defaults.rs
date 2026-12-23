use plugin_harness::scenario;
use serde_json::json;

scenario!(fills_in_the_defaults, |app| {
   app.setting("age").pick("3600");
   app.setting("uses").pick("5");
   let made = app.request(
      "POST",
      "/channels/9/invites",
      &json!({ "max_age": 604_800, "max_uses": 0 }),
   );

   assert_eq!(
      made,
      Some(json!({ "max_age": 3600, "max_uses": 5, "temporary": false }))
   );
});

scenario!(leaves_what_you_picked, |app| {
   let picked = json!({ "max_age": 1800, "max_uses": 0 });

   assert_eq!(
      app.request("POST", "/channels/9/invites", &picked),
      Some(picked)
   );
});
