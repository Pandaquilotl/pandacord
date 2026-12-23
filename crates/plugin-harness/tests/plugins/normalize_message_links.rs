use plugin_harness::scenario;

scenario!(drops_the_client_from_a_link, |app| {
   assert_eq!(
      app.send("see https://canary.discord.com/channels/1/2/3")
         .as_deref(),
      Some("see https://discord.com/channels/1/2/3")
   );
});
