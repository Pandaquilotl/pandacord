use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(takes_the_message_away_here, |app| {
   app.row("Hide Message").press(&Message::new(10));

   let gone = app.made_up();
   assert_eq!(
      (&gone[0]["id"], &gone[0]["channel_id"]),
      (&json!("10"), &json!("1"))
   );
   assert!(app.requests().is_empty());
});
