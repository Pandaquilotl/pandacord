use phoenix_runtime::Tweak;
use plugin_harness::scenario;

scenario!(takes_the_folder_column, |app| {
   assert_eq!(app.tweaks(), [Tweak::FolderSidebar]);
});

scenario!(keeps_one_folder_open, |app| {
   app.setting("single").switch(true);
   let server = app.server();

   assert_eq!(app.folders(&[7], Some(server)), []);
   assert_eq!(app.folders(&[7, 8], Some(server)), [(7, false)]);
});

scenario!(closes_folders_in_dms, |app| {
   app.setting("leave").switch(true);
   let server = app.server();

   assert_eq!(app.folders(&[7], Some(server)), []);
   assert_eq!(app.folders(&[7], None), [(7, false)]);
});
