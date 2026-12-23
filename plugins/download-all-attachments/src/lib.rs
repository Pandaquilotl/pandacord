// Original authors: dhopcs (206309860038410240), sprxsheep (130964561900732416)
//
// DownloadAllAttachments for Pandacord, a port of DownloadAllAttachments
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/downloadAllAttachments
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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

use base::{
   choice,
   message_row,
   warn,
};
use sunbird::plugin::{
   entities::Message,
   host::sleep,
   ui::{
      choose,
      open_url,
   },
};

fn files(message: &Message) -> Vec<String> {
   message
      .attachments()
      .iter()
      .filter_map(|file| file.url())
      .collect()
}

struct DownloadAllAttachments;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Opens every file attached to a message in your browser, to save them in one go.",
   version: "0.2.0",
   author: "dhopcs, sprxsheep",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for DownloadAllAttachments {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Download All Attachments", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      files(message).len() > 1
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let files = files(message);
      let go = choose(
         Some("Download all attachments".to_owned()),
         Some(format!(
            "This opens {} files in your browser. Only do this if you trust the sender.",
            files.len()
         )),
         vec![choice("Open them"), choice("Cancel")],
      )
      .await;
      if go != Some(0) {
         return;
      }
      for file in files {
         if let Err(err) = open_url(&file) {
            warn(&format!("could not open a file: {}", err.name()));
         }
         sleep(400).await;
      }
   }
}
