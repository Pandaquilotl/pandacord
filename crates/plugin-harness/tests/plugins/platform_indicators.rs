use phoenix_runtime::Decoration;
use plugin_harness::scenario;
use serde_json::json;

scenario!(names_the_devices, |app| {
   app.dispatch(
      "PRESENCE_UPDATE",
      &json!({
         "user": { "id": "5" }, "status": "online",
         "client_status": { "desktop": "online", "mobile": "idle" },
      }),
   );
   assert_eq!(app.drawn(Decoration::MemberName, 5), ["PC, phone"]);

   app.dispatch(
      "PRESENCE_UPDATE",
      &json!({
         "user": { "id": "5" }, "status": "offline", "client_status": {},
      }),
   );
   assert!(app.drawn(Decoration::MemberName, 5).is_empty());
});
