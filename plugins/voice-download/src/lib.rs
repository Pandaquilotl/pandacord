// Original authors: puv (469441552251355137)
//
// VoiceDownload for Pandacord, a port of VoiceDownload
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/voiceDownload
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

use base::{
   items,
   message_row,
};
use sunbird::plugin::{
   entities::{
      Message,
      MessageFlags,
   },
   ui::{
      open_url,
      toast,
   },
};

fn recording(message: &Message) -> Option<String> {
   if !message.flags().contains(MessageFlags::IS_VOICE_MESSAGE) {
      return None;
   }
   base::text(items(&message.json(), "attachments").first()?, "url")
}

struct VoiceDownload;

#[sunbird_sdk::plugin(
   grants: [http],
   description: "Adds a download option to voice messages.",
   version: "0.2.0",
   author: "puv",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for VoiceDownload {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Download Voice Message", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      recording(message).is_some()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      if let Some(url) = recording(message)
         && open_url(&url).is_err()
      {
         toast("Could not open the voice message");
      }
   }
}
