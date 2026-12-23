use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_shared_servers_with_roles, |app| {
   app.answer(
      "GET",
      "/users/5/profile",
      200,
      &json!({
         "mutual_guilds": [{ "id": "70", "nick": "Bao" }],
      }),
   );
   app.cache(
      "guilds",
      &[70],
      &json!({
         "properties": { "name": "Panda Den", "owner_id": "5" },
         "roles": [
            { "id": "71", "name": "Low", "position": 1 },
            { "id": "72", "name": "High", "position": 2 },
         ],
      }),
   );
   app.cache(
      "members",
      &[70, 5],
      &json!({
         "roles": ["71", "72"],
         "joined_at": "2024-05-06T12:00:00.000000+00:00",
      }),
   );

   let page = app.tab(5);
   assert_eq!(page.texts(), [
      "Panda Den (owner)",
      "Bao, joined Mon May 06 2024",
      "High, Low"
   ]);
   page.press(0);
   assert_eq!(app.opened(), ["discord://-/channels/70"]);
});
