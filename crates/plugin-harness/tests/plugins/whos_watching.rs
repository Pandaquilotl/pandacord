use plugin_harness::scenario;
use serde_json::json;

scenario!(names_who_watches_my_stream, |app| {
   let viewer = app.user();
   let key = format!("guild:70:80:{}", app.me());
   app.dispatch(
      "STREAM_UPDATE",
      &json!({
         "stream_key": key, "viewer_ids": [viewer.id().to_string()],
      }),
   );
   let panel = app.panel().expect("the panel is drawn");
   assert_eq!(panel.title, "1 person is watching");
   assert_eq!(panel.subtitle, viewer.username());

   app.dispatch("STREAM_DELETE", &json!({ "stream_key": key }));
   assert_eq!(app.panel(), None);
});

scenario!(ignores_someone_elses_stream, |app| {
   app.dispatch(
      "STREAM_UPDATE",
      &json!({
         "stream_key": "guild:70:80:5", "viewer_ids": ["1"],
      }),
   );

   assert_eq!(app.panel(), None);
});
