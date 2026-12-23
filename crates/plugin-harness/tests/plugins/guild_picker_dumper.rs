use plugin_harness::{
   MenuTarget,
   scenario,
};
use serde_json::json;

scenario!(copies_the_emoji_links, |app| {
   app.cache(
      "guilds",
      &[70],
      &json!({
         "emojis": [{ "id": "1", "name": "po" }, { "id": "2", "name": "bao", "animated": true }],
      }),
   );
   app.cache(
      "guild_stickers",
      &[70],
      &json!([{ "id": "3", "name": "hi", "format_type": 4 }]),
   );
   let row = app.menu(MenuTarget::Guild, "Copy Links To");
   row.press_row(0, 70);
   row.press_row(1, 70);

   assert_eq!(app.copied(), [
      "po: https://cdn.discordapp.com/emojis/1.png\nbao: https://cdn.discordapp.com/emojis/2.gif",
      "hi: https://media.discordapp.net/stickers/3.gif",
   ]);
});
