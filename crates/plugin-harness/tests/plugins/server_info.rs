use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(tells_about_a_server, |app| {
   let owner = app.user();
   let server = app.server();
   let _one = server.channel();
   app.cache(
      "guilds",
      &[server.id()],
      &json!({
         "properties": {
            "name": "Panda Den", "owner_id": owner.id().to_string(),
            "premium_tier": 2, "premium_subscription_count": 7,
         },
         "roles": [{}, {}], "emojis": [{}], "member_count": 4,
      }),
   );
   app.menu(MenuTarget::Guild, "Server Info")
      .press(server.id());

   let page = app.page();
   assert_eq!(page.title(), "Panda Den");
   let text = page.texts().join("\n");
   for line in [
      &format!("Owner: @{} ({})", owner.username(), owner.id()),
      "Members: 4",
      "Channels you can see: 1",
      "Roles: 2",
      "Emojis: 1",
      "Boosts: 7 (level 2)",
   ] {
      assert!(
         text.lines().any(|known| known == line),
         "{line} is not in {text}"
      );
   }
});
