use phoenix_runtime::CommandOutcome;
use plugin_harness::scenario;

scenario!(adds_a_face, |app| {
   assert_eq!(
      app.command("bear", ""),
      CommandOutcome::Send("ʕ•ᴥ•ʔ".to_owned())
   );
   assert_eq!(
      app.command("smug", "ha"),
      CommandOutcome::Send("ha ಠ_ಠ".to_owned())
   );
});
