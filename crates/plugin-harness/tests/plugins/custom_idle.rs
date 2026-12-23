use plugin_harness::scenario;
use serde_json::json;

scenario!(stays_online_when_away, |app| {
   let sent = app.frame(
      3,
      &json!({ "status": "idle", "since": 5, "afk": true, "activities": [] }),
   );

   assert_eq!(
      sent,
      Some(json!({
         "status": "online", "since": null, "afk": false, "activities": [],
      }))
   );
});

scenario!(leaves_an_idle_status_you_picked, |app| {
   let picked = json!({ "status": "idle", "since": 0, "afk": false, "activities": [] });

   assert_eq!(app.frame(3, &picked), Some(picked));
});
