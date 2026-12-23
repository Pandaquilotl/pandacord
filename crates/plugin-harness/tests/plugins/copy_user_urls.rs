use plugin_harness::{
   MenuTarget,
   scenario,
};

scenario!(copies_the_link, |app| {
   app.menu(MenuTarget::User, "Copy User URL").press(5);

   assert_eq!(app.copied(), ["https://discord.com/users/5"]);
});
