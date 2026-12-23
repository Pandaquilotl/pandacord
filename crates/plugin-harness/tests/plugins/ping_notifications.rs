use plugin_harness::{
   Banner,
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(tells_of_a_friend_in_a_server_once, |app| {
   let server = app.server();
   app.dispatch(
      "RELATIONSHIP_ADD",
      &json!({ "id": "2", "type": 1, "user": { "id": "2" } }),
   );
   for id in [10, 11] {
      app.gateway(
         Event::MessageCreate,
         &Message::new(id).in_server(server).saying("hey"),
      );
   }
   app.gateway(
      Event::MessageCreate,
      &Message::new(12).in_server(server).by(3).saying("hey"),
   );

   assert_eq!(app.banners(), [Banner {
      title: "someone wrote in a server".to_owned(),
      body:  "hey".to_owned(),
   }]);
});
