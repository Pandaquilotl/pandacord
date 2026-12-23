use plugin_harness::scenario;
use serde_json::json;

scenario!(tells_when_a_friend_removes_you, |app| {
   let friend = app.user();
   app.cache(
      "relationships",
      &[friend.id()],
      &json!({ "id": friend.id().to_string(), "type": 1 }),
   );
   app.restart();
   app.dispatch(
      "RELATIONSHIP_REMOVE",
      &json!({ "id": friend.id().to_string(), "type": 1 }),
   );

   assert_eq!(
      app.banners()[0].title,
      format!("{} removed you as a friend", friend.username())
   );
});

scenario!(stays_quiet_when_you_did_it, |app| {
   let _sent = app.request("DELETE", "/users/@me/relationships/5", &json!({}));
   app.dispatch("RELATIONSHIP_REMOVE", &json!({ "id": "5", "type": 1 }));
   let _left = app.request("DELETE", "/users/@me/guilds/70", &json!({}));
   app.dispatch("GUILD_DELETE", &json!({ "id": "70" }));

   assert_eq!(app.banners(), []);
});

scenario!(tells_apart_an_outage_and_a_kick, |app| {
   app.dispatch("GUILD_DELETE", &json!({ "id": "70", "unavailable": true }));
   assert_eq!(app.banners(), []);
   app.dispatch("GUILD_DELETE", &json!({ "id": "71" }));
   assert_eq!(app.banners()[0].title, "You are no longer in a server");
});
