use phoenix_runtime::Decoration;
use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(draws_the_badges_someone_has, |app| {
   let badges = |user| {
      app.decorations(Decoration::AuthorName, user)
         .iter()
         .flat_map(|drawn| &drawn.pieces)
         .map(|piece| piece.icons.len())
         .sum::<usize>()
   };
   app.cache(
      "users",
      &[5],
      &json!({ "id": "5", "username": "po", "public_flags": 1 << 22 | 1 << 6 }),
   );

   assert_eq!(badges(5), 2);
   assert_eq!(badges(6), 0);
   app.gateway(
      Event::MessageCreate,
      &Message::new(10).with(
         "author",
         json!({
            "id": "6", "username": "bao", "public_flags": 1,
         }),
      ),
   );
   assert_eq!(badges(6), 1);
});
