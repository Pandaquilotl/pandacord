use plugin_harness::{
   App,
   scenario,
};
use serde_json::json;

fn status(app: &App, status: &str, kind: u8) -> String {
   let presence = json!({ "status": status, "activities": [{ "type": kind, "name": "x" }] });
   let sent = app.frame(3, &presence).expect("the status goes out");
   sent["status"].as_str().unwrap_or_default().to_owned()
}

scenario!(sets_do_not_disturb_in_a_game, |app| {
   assert_eq!(status(app, "online", 0), "dnd");
});

scenario!(sets_the_picked_status, |app| {
   app.setting("status").pick("idle");

   assert_eq!(status(app, "online", 0), "idle");
});

scenario!(leaves_music_and_invisible_alone, |app| {
   assert_eq!(status(app, "online", 2), "online");
   assert_eq!(status(app, "invisible", 0), "invisible");
});
