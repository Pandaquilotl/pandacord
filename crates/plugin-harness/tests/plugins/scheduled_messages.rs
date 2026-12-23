use plugin_harness::scenario;

scenario!(lists_and_cancels, |app| {
   let _channel = app.dm().open();
   drop(app.command("schedule", "2h30m good morning"));
   drop(app.command("scheduled", ""));
   drop(app.command("scheduled", "1"));
   drop(app.command("scheduled", ""));

   let toasts = app.toasts();
   assert!(
      toasts[0].starts_with("Message 1 goes out <t:"),
      "{toasts:?}"
   );
   assert!(toasts[1].ends_with(": good morning"), "{toasts:?}");
   assert_eq!(toasts[2..], [
      "Message 1 is cancelled.",
      "Nothing is scheduled."
   ]);
   assert!(app.requests().is_empty());
});

scenario!(asks_for_a_time_it_can_read, |app| {
   let _channel = app.dm().open();
   drop(app.command("schedule", "soon hi"));

   assert_eq!(app.toasts(), [
      "Write the time like 10m, 2h30m, 1d or 18:30."
   ]);
});
