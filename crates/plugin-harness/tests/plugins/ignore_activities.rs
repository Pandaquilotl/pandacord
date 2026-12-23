use plugin_harness::{
   App,
   scenario,
};
use serde_json::json;

fn shown(app: &App) -> Vec<String> {
   let sent = app.frame(
      3,
      &json!({ "status": "online", "activities": [
      { "type": 0, "name": "Secret Game" },
      { "type": 2, "name": "Spotify" },
      { "type": 4, "name": "Custom Status" },
   ] }),
   );
   let sent = sent.expect("the status goes out");
   let activities = sent["activities"].as_array().expect("a list");
   activities
      .iter()
      .map(|activity| activity["name"].as_str().unwrap_or_default().to_owned())
      .collect()
}

scenario!(hides_the_ones_listed, |app| {
   app.setting("names").text("secret game");
   assert_eq!(shown(app), ["Spotify", "Custom Status"]);
   app.setting("only").switch(true);
   assert_eq!(shown(app), ["Secret Game", "Custom Status"]);
   app.setting("all").switch(true);
   assert_eq!(shown(app), ["Custom Status"]);
});
