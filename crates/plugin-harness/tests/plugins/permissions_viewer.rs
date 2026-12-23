use plugin_harness::scenario;
use serde_json::json;

scenario!(names_where_a_permission_comes_from, |app| {
   let server = app.server();
   let channel = server.channel().open();
   app.cache(
      "guilds",
      &[server.id()],
      &json!({
         "properties": { "owner_id": "9" },
         "roles": [
            { "id": server.id().to_string(), "name": "@everyone", "permissions": "1024" },
            { "id": "71", "name": "Keeper", "permissions": "8192" },
         ],
      }),
   );
   app.cache(
      "channels",
      &[server.id(), channel.id()],
      &json!({
         "id": channel.id().to_string(), "type": 0,
         "permission_overwrites": [{ "id": "71", "allow": "2048", "deny": "8192" }],
      }),
   );
   app.cache("members", &[server.id(), 5], &json!({ "roles": ["71"] }));
   drop(app.command("permissions", "<@5>"));

   let page = app.page();
   let text = page.texts().join("\n");
   let (may, may_not) = text.split_once("May not:").expect("both parts");
   assert!(may.contains("View channel (@everyone)"), "{text}");
   assert!(
      may.contains("Send messages (this channel's rules)"),
      "{text}"
   );
   assert!(
      may_not.contains("Manage messages (taken away in this channel)"),
      "{text}"
   );
});
