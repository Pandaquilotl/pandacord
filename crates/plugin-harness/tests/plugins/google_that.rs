use phoenix_runtime::CommandOutcome;
use plugin_harness::scenario;

scenario!(sends_a_search_link, |app| {
   assert_eq!(
      app.command("google", "red panda?"),
      CommandOutcome::Send("https://www.google.com/search?q=red%20panda%3F".to_owned())
   );
});
