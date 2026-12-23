use std::time::Duration;

use plugin_harness::{
   Message,
   scenario,
};

scenario!(opens_every_file_once_agreed, |app| {
   let message = Message::new(10).file("a.png").file("b.png");
   let row = app.row("Download All Attachments");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).file("a.png")));
   app.pick(0);
   row.press(&message);
   app.elapse(Duration::from_millis(1000));

   assert_eq!(app.opened().len(), 2);
});

scenario!(opens_nothing_when_cancelled, |app| {
   app.pick(1);
   app.row("Download All Attachments")
      .press(&Message::new(10).file("a.png").file("b.png"));

   assert!(app.opened().is_empty());
});
