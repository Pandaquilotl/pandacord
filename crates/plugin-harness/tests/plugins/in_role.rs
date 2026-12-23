use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_who_has_a_role, |app| {
   let server = app.server();
   let _channel = server.channel().open();
   let known = app.user();
   app.answer(
      "GET",
      &format!("/guilds/{}/roles/99/member-ids", server.id()),
      200,
      &json!([known.id().to_string(), "12345",]),
   );
   drop(app.command("inrole", "<@&99>"));

   assert_eq!(
      app.page().texts().join("\n"),
      format!(
         "2 with this role\n\n@{}\n\n1 of them are people Discord has not loaded yet.",
         known.username()
      )
   );
});
