// Original authors: yash (889150838658977874)
//
// HideMessages for Pandacord, a port of HideMessages
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/hideMessages
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;

use base::message_row;
use sunbird::plugin::{
   entities::Message,
   messages::delete_local,
   ui::toast,
};

struct HideMessages;

#[sunbird_sdk::plugin(
   grants: [messages],
   description: "Adds Hide Message to the message menu. The message is hidden only for you, until Discord loads it again.",
   version: "0.2.0",
   author: "yash",
   platform: "desktop",
)]
impl Plugin for HideMessages {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Hide Message", false)
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      if let (Some(channel), Some(id)) = (message.channel(), message.id())
         && !delete_local(channel, id)
      {
         toast("Could not hide this message");
      }
   }
}
