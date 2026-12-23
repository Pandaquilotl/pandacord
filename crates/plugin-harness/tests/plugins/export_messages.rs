use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(copies_a_channel_oldest_first, |app| {
   app.answer(
      "GET",
      "/channels/9/messages",
      200,
      &json!([
         { "id": "2", "timestamp": "2026-01-02T03:04:06.000000+00:00", "content": "later",
           "author": { "username": "po" } },
         { "id": "1", "timestamp": "2026-01-02T03:04:05.000000+00:00", "content": "first",
           "author": { "username": "bao" }, "attachments": [{ "url": "https://x/a.png" }] },
      ]),
   );
   app.menu(MenuTarget::Channel, "Copy Messages")
      .press_row(0, 9);

   assert_eq!(app.copied(), [
      "[2026-01-02 03:04:05] bao: first https://x/a.png\n[2026-01-02 03:04:06] po: later",
   ]);
});
