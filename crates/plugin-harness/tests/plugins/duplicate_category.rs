use std::time::Duration;

use plugin_harness::{
   Api,
   MenuTarget,
   Method,
   scenario,
};
use serde_json::json;

scenario!(copies_the_category_and_its_channels, |app| {
   app.dispatch(
      "CHANNEL_CREATE",
      &json!({ "id": "80", "guild_id": "70", "type": 4, "name": "Zoo" }),
   );
   app.answer(
      "GET",
      "/guilds/70/channels",
      200,
      &json!([
         { "id": "80", "type": 4, "name": "Zoo" },
         { "id": "81", "type": 0, "name": "pandas", "parent_id": "80", "position": 1 },
         { "id": "82", "type": 0, "name": "elsewhere" },
      ]),
   );
   app.answer("POST", "/guilds/70/channels", 201, &json!({ "id": "90" }));
   let row = app.menu(MenuTarget::Channel, "Duplicate Category");
   assert!(row.shown_on(80));
   assert!(!row.shown_on(81));
   app.pick(0);
   row.press(80);
   app.elapse(Duration::from_millis(1500));

   let made = app.requests().into_iter().filter(|request| {
      matches!(request, Api::Other {
         method: Method::Post,
         ..
      })
   });
   assert_eq!(made.count(), 2);
   assert_eq!(app.toasts(), ["Copied Zoo"]);
});
