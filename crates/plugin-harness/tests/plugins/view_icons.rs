use phoenix_runtime::Tweak;
use plugin_harness::scenario;

scenario!(lets_an_opened_avatar_be_copied_and_saved, |app| {
   assert_eq!(app.tweaks(), [Tweak::SaveAvatars]);
});

scenario!(adds_a_row_for_a_persons_pictures, |app| {
   assert_eq!(app.user_action().label(), "View Images");
});
