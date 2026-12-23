use phoenix_runtime::CommandOutcome;
use plugin_harness::scenario;

scenario!(shows_it_only_here, |app| {
   let _channel = app.dm().open();
   assert_eq!(
      app.command("preview", r"**hi**\nyou"),
      CommandOutcome::Nothing
   );

   assert_eq!(app.made_up()[0]["content"], "**hi**\nyou");
   assert!(app.requests().is_empty());
});
