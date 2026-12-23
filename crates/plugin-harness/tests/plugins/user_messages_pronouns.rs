use phoenix_runtime::Decoration;
use plugin_harness::{
   Read,
   scenario,
};
use serde_json::{
   Value,
   json,
};

scenario!(remembers_a_profile_you_opened, |app| {
   let profile = json!({
      "user": { "id": "5" }, "user_profile": { "pronouns": "They/Them" },
   });
   let _seen = app.reads::<Value>(Read::Profile { user: 5 }, &profile);

   assert_eq!(app.drawn(Decoration::AuthorName, 5), ["they/them"]);
   app.restart();
   assert_eq!(app.drawn(Decoration::AuthorName, 5), ["they/them"]);
});
