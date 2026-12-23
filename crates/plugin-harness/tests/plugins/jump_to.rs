use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(goes_to_both_ends, |app| {
   let server = app.server();
   let channel = server.channel().id();
   app.answer(
      "GET",
      &format!("/channels/{channel}/messages?limit=1"),
      200,
      &json!([{ "id": "99" }]),
   );
   app.answer(
      "GET",
      &format!("/channels/{channel}/messages?after=0"),
      200,
      &json!([{ "id": "5" }]),
   );
   let row = app.menu(MenuTarget::Channel, "Jump To");
   row.press_row(0, channel);
   row.press_row(1, channel);

   let place = format!("discord://-/channels/{}/{channel}", server.id());
   assert_eq!(app.opened(), [format!("{place}/5"), format!("{place}/99")]);
});
