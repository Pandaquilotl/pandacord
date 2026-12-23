// Original authors: whqwert (586239091520176128)
//
// RevealAllSpoilers for Pandacord, a port of RevealAllSpoilers
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/revealAllSpoilers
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;

use base::{
   Regex,
   message_row,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   entities::Message,
   types::Place,
};

fn spoiler() -> Regex {
   Regex::new(r"\|\|([\s\S]+?)\|\|", "g")
}

struct RevealAllSpoilers;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Shows a message with all of its spoilers revealed.",
   version: "0.2.0",
   author: "whqwert",
   platform: "desktop",
)]
impl Plugin for RevealAllSpoilers {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Reveal Spoilers", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      message
         .content()
         .is_some_and(|content| spoiler().test(&content))
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let content = message.content().unwrap_or_default();
      sheet::show("Spoilers revealed", &spoiler().swap(&content, "$1"), false);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
