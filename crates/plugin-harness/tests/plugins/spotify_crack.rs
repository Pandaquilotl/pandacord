use phoenix_runtime::Tweak;
use plugin_harness::scenario;

scenario!(holds_what_is_switched_on, |app| {
   assert_eq!(app.tweaks(), [
      Tweak::SpotifyKeepActivityWhenIdle,
      Tweak::SpotifyKeepPlayingInVoice,
   ]);
   app.setting("idle").switch(false);
   assert_eq!(app.tweaks(), [Tweak::SpotifyKeepPlayingInVoice]);
});
