// Original authors: Syncxv (549244932213309442)
//
// PreviewMessage for Pandacord, a port of PreviewMessage
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/previewMessage
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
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
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;

use sunbird::plugin::{
   commands::Outcome,
   messages::add_local,
   types::Place,
};

struct PreviewMessage;

#[sunbird_sdk::plugin(
   grants: [messages],
   description: "Adds /preview, which shows you how a message will look before you send it.",
   version: "0.2.0",
   author: "Syncxv",
   platform: "desktop",
)]
impl Plugin for PreviewMessage {
   async fn init() -> Result<(), String> {
      slash::add(0_u32, "preview", "Shows a message only to you", vec![
         slash::typed("message", "The message to preview", true),
      ])
   }

   async fn command(_tag: u32, args: String, place: Place) -> Outcome {
      let text = args.trim().replace(r"\n", "\n");
      if text.is_empty() {
         return Outcome::None;
      }
      match place
         .channel
         .and_then(|channel| add_local(channel, &text, "Preview"))
      {
         Some(_) => Outcome::None,
         None => Outcome::Reply(text),
      }
   }
}
