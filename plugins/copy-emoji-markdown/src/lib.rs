// Original authors: Happy enderman (1083437693347827764), Vishnya
// (282541644484575233)
//
// CopyEmojiMarkdown for Pandacord, a port of CopyEmojiMarkdown
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyEmojiMarkdown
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
   Regex,
   message_row,
};
use sunbird::plugin::{
   entities::Message,
   ui::{
      copy,
      toast,
   },
};

fn emojis(message: &Message) -> Vec<String> {
   let content = message.content().unwrap_or_default();
   let mut found = Vec::new();
   for emoji in Regex::new(r"<a?:\w+:\d+>", "g").find(&content) {
      if !found.iter().any(|known| known == emoji.whole()) {
         found.push(emoji.whole().to_owned());
      }
   }
   found
}

struct CopyEmojiMarkdown;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Copies the custom emojis in a message as text you can paste into your own.",
   version: "0.2.0",
   author: "Happy enderman, Vishnya",
   platform: "desktop",
)]
impl Plugin for CopyEmojiMarkdown {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Copy Emoji Markdown", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !emojis(message).is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let found = emojis(message);
      copy(&found.join(" "));
      toast(&match found.len() {
         1 => "Emoji copied".to_owned(),
         count => format!("{count} emojis copied"),
      });
   }
}
