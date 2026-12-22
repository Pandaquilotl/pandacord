use phoenix_runtime::MountSlot;
use plugin_harness::{
   App,
   Draft,
   Host,
   scenario,
};

scenario!(sends_a_prefixed_message_silently, |app| {
   let sent = app
      .post(Draft::new("!s hello"))
      .expect("the message is sent");

   assert!(sent.silent());
   assert_eq!(sent.content(), "hello");
});

scenario!(notifies_for_the_message_after_a_silent_one, |app| {
   let _silent = app.post(Draft::new("!s hello"));

   let sent = app.post(Draft::new("hello")).expect("the message is sent");

   assert!(!sent.silent());
});

scenario!(silences_everything_when_set_to, |app| {
   app.setting("always").switch(true);

   let sent = app.post(Draft::new("hello")).expect("the message is sent");

   assert!(sent.silent());
});

fn has_button(app: &App) -> bool {
   // Phones have no message box button.
   !matches!(app.host(), Host::Android | Host::Ios)
}

scenario!(silences_only_the_next_message_from_the_button, |app| {
   if !has_button(app) {
      return;
   }
   app.button(MountSlot::ComposerActions).press();

   let first = app.post(Draft::new("hello")).expect("the message is sent");
   let second = app.post(Draft::new("hello")).expect("the message is sent");

   assert!(first.silent());
   assert!(!second.silent());
   assert_eq!(
      app.button(MountSlot::ComposerActions).label(),
      "Send silently (off)"
   );
});

scenario!(keeps_the_button_on_when_set_to, |app| {
   if !has_button(app) {
      return;
   }
   app.setting("sticky").switch(true);
   app.button(MountSlot::ComposerActions).press();

   let _first = app.post(Draft::new("hello"));
   let second = app.post(Draft::new("hello")).expect("the message is sent");

   assert!(second.silent());
   assert_eq!(
      app.button(MountSlot::ComposerActions).label(),
      "Send silently (on)"
   );
});
