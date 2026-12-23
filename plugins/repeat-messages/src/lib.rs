// Original authors: ✨Tolgchu✨ (329671025312923648), thororen
// (848339671629299742)
//
// RepeatMessages for Pandacord, a port of RepeatMessages
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/repeatMessages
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
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use base::message_row;
use sunbird::plugin::{
   discord_write::WriteMethod,
   entities::Message,
   ui::toast,
};

struct RepeatMessages;

#[sunbird_sdk::plugin(
   grants: [discord_write],
   description: "Adds Repeat to the message menu, which sends the same text again without pinging anyone.",
   version: "0.2.0",
   author: "✨Tolgchu✨, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for RepeatMessages {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Repeat", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      message.content().is_some_and(|content| !content.is_empty())
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let (Some(channel), Some(content)) = (message.channel(), message.content()) else {
         return;
      };
      let body = base::object([
         ("content", content.to_json().as_str()),
         ("allowed_mentions", r#"{"parse":[]}"#),
      ]);
      let path = format!("/channels/{channel}/messages");
      if writes::call(WriteMethod::Post, &path, Some(&body))
         .await
         .is_err()
      {
         toast("Could not repeat this message");
      }
   }
}
