use plugin_harness::{
   MenuTarget,
   scenario,
};

scenario!(copies_a_mention, |app| {
   app.menu(MenuTarget::User, "Copy Mention").press(5);

   assert_eq!(app.copied(), ["<@5>"]);
});
