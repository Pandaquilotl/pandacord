use plugin_harness::{
   Message,
   scenario,
};

scenario!(copies_each_emoji_once, |app| {
   let message = Message::new(10).saying("<:a:1> hi <a:b:2> <:a:1>");
   let row = app.row("Copy Emoji Markdown");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).saying("hi")));
   row.press(&message);

   assert_eq!(app.copied(), ["<:a:1> <a:b:2>"]);
   assert_eq!(app.toasts(), ["2 emojis copied"]);
});
