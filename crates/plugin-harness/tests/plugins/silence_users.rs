use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(takes_their_pings_away, |app| {
   app.setting("users").text("2");
   let ping = |id| Message::new(id).with("mentions", json!([{ "id": "1" }]));

   let theirs = app
      .receive(Event::MessageCreate, &ping(10))
      .expect("it still shows");
   assert!(theirs.mentions().is_empty());
   let others = app
      .receive(Event::MessageCreate, &ping(11).by(3))
      .expect("it still shows");
   assert_eq!(others.mentions(), [1]);
});
