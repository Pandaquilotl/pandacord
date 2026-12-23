use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_shared_group_chats, |app| {
   app.answer(
      "GET",
      "/users/@me/channels",
      200,
      &json!([
         { "id": "1", "type": 3, "name": "Zoo", "recipients": [{ "id": "5" }, { "id": "6" }] },
         { "id": "2", "type": 3, "recipients": [{ "id": "6", "username": "bao" }] },
         { "id": "3", "type": 1, "recipients": [{ "id": "5" }] },
      ]),
   );

   assert_eq!(app.tab(5).texts(), ["Zoo", "3 members"]);
   assert_eq!(app.tab(7).texts(), ["You share no group chats."]);
});
