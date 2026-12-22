// Original authors: Juby210 (324622488644616195), AutumnVN
// (393694671383166998), Nuckyz (235834946571337729)
//
// BetterFolders for Pandacord, a port of BetterFolders
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/betterFolders
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It follows the original's description, but none of the original's code
// is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;

use std::cell::RefCell;

use base::{
   keep,
   warn,
};
use sunbird::plugin::ui::{
   ServerFolders,
   set_server_folder,
   watch_server_folders,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "column",
      title = "Show open folders in their own column",
      default = true,
      tweak = FolderSidebar
   )]
   column: bool,
   #[setting(
      key = "single",
      title = "Keep only one folder open at a time",
      default = false
   )]
   single: bool,
   #[setting(
      key = "leave",
      title = "Close folders when I go to my DMs",
      default = false
   )]
   leave:  bool,
}

thread_local! {
   /// What the server list showed last, `None` before the first look at it.
   static SHOWN: RefCell<Option<ServerFolders>> = const { RefCell::new(None) };
}

struct BetterFolders;

#[sunbird_sdk::plugin(
   settings: Options, grants: [],
   description: "Shows the servers of open folders in a column of their own.",
   version: "0.2.0",
   author: "Juby210, AutumnVN, Nuckyz",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for BetterFolders {
   async fn init() -> Result<(), String> {
      keep(watch_server_folders(0)?);
      Ok(())
   }

   async fn server_folders(_tag: u32, folders: ServerFolders) {
      let options = Options::load();
      let open = folders.open.clone();
      let in_dms = folders.guild.is_none();
      let before = SHOWN.replace(Some(folders));
      let left = in_dms && before.as_ref().is_some_and(|before| before.guild.is_some());
      let known = before.map(|before| before.open).unwrap_or_default();
      let fresh = open.iter().copied().find(|folder| !known.contains(folder));
      for folder in open {
         let close = if left && options.leave {
            true
         } else {
            options.single && fresh.is_some_and(|fresh| fresh != folder)
         };
         if close && let Err(err) = set_server_folder(folder, false) {
            warn(&format!("could not close a folder: {}", err.name()));
         }
      }
   }
}
