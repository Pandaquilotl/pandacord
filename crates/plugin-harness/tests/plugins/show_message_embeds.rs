use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(adds_the_embeds_here, |app| {
   app.answer(
      "POST",
      "/unfurler/embed-urls",
      200,
      &json!({
         "embeds": [{ "url": "https://example.com/a", "title": "A page" }],
      }),
   );
   let message = Message::new(10).saying("see https://example.com/a.");
   let row = app.row("Show Embeds");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).saying("https://example.com").embed()));
   row.press(&message);

   assert_eq!(app.made_up()[0]["embeds"][0]["title"], "A page");
});
