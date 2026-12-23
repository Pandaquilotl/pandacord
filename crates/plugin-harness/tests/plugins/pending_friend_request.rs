use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(cancels_a_request_you_sent, |app| {
   app.answer("DELETE", "/users/@me/relationships/5", 200, &json!(null));
   app.dispatch(
      "RELATIONSHIP_ADD",
      &json!({ "id": "5", "type": 4, "user": { "id": "5" } }),
   );
   let row = app.menu(MenuTarget::User, "Cancel Friend Request");
   assert!(row.shown_on(5));
   assert!(!row.shown_on(6));
   row.press(5);

   assert_eq!(app.toasts(), ["Friend request canceled"]);
   assert!(!row.shown_on(5));
});
