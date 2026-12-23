use phoenix_runtime::CommandOutcome;
use plugin_harness::scenario;
use serde_json::json;

scenario!(sends_the_song_playing, |app| {
   assert_eq!(app.command("track", ""), CommandOutcome::Nothing);
   let presence = json!({ "status": "online", "activities": [
      { "type": 2, "name": "Spotify", "sync_id": "abc" },
   ] });
   assert_eq!(app.frame(3, &presence), Some(presence));

   assert_eq!(
      app.command("track", ""),
      CommandOutcome::Send("https://open.spotify.com/track/abc".to_owned())
   );
});
