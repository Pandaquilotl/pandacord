use plugin_harness::scenario;
use serde_json::json;

scenario!(lists_the_invites, |app| {
   app.answer(
      "GET",
      "/users/@me/invites",
      200,
      &json!([{ "code": "abc", "uses": 2 }]),
   );
   drop(app.command("friendcode", "list"));

   assert_eq!(app.toasts(), ["https://discord.gg/abc (used 2 times)"]);
});

scenario!(makes_one, |app| {
   app.answer("POST", "/users/@me/invites", 200, &json!({ "code": "new" }));
   drop(app.command("friendcode", "create"));

   assert_eq!(app.toasts(), ["Your friend invite: https://discord.gg/new"]);
});
