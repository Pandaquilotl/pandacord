use plugin_harness::{
   Message,
   scenario,
};
use serde_json::json;

scenario!(tells_about_the_server, |app| {
   app.answer(
      "GET",
      "/invites/abc",
      200,
      &json!({
         "guild": { "name": "Panda Den", "description": "Bamboo", "features": ["VERIFIED"] },
         "approximate_member_count": 12,
         "approximate_presence_count": 3,
         "inviter": { "id": "5", "username": "po", "global_name": "Po" },
         "expires_at": null,
      }),
   );
   let message = Message::new(10).saying("join discord.gg/abc");
   let row = app.row("About This Invite");
   assert!(row.shown_on(&message));
   row.press(&message);

   let page = app.page();
   assert_eq!(page.title(), "Panda Den");
   assert_eq!(
      page.texts().join("\n"),
      "Bamboo\nMembers: 12, 3 online\nInvited by: Po (@po, 5)\nRuns out: never\nServer is: \
       verified"
   );
});

scenario!(says_when_an_invite_is_gone, |app| {
   app.answer("GET", "/invites/abc", 404, &json!({}));
   app.row("About This Invite")
      .press(&Message::new(10).saying("discord.gg/abc"));

   assert_eq!(app.toasts(), ["This invite does not work anymore"]);
});
