// Original authors: V (343383572805058560), rini, Im_Banana
// (635250116688871425), krystalskullofficial (929208515883569182)
//
// Signature for Pandacord, a port of Signature
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/signature
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Changed in December 2026: rewritten for Pandacord, and converted to Rust
// later that month. It does what the original's description says, but none of
// the original's code is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;

use base::keep;
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   messages::hook_send,
   types::Place,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "signature",
      title = "Signature",
      description = "Added to the end of each message you send. Empty adds nothing.",
      default = ""
   )]
   signature: String,
   #[setting(
      key = "newLine",
      title = "On its own line",
      description = "Off puts it after a space at the end of the last line",
      default = true
   )]
   new_line:  bool,
}

struct Signature;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Adds a signature of your choice to the end of your messages.",
   version: "0.2.0",
   author: "V, rini, Im_Banana, krystalskullofficial",
   platform: "desktop",
)]
impl Plugin for Signature {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let options = Options::load();
      let (text, signature) = (text.trim_end(), options.signature.trim());
      if signature.is_empty() || text.is_empty() || text.ends_with(signature) {
         return SendVerdict::Keep;
      }
      let gap = if options.new_line { '\n' } else { ' ' };
      SendVerdict::Replace(format!("{text}{gap}{signature}"))
   }
}
