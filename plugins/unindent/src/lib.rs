// Original authors: V (343383572805058560)
//
// Unindent for Pandacord, a port of Unindent
// https://github.com/Equicord/Equicord/tree/main/src/plugins/unindent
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

use base::{
   Regex,
   keep,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   messages::hook_send,
   types::Place,
};

fn dedent(code: &str) -> String {
   let lines = code.split('\n').collect::<Vec<_>>();
   let indent = lines
      .iter()
      .filter(|line| !line.trim().is_empty())
      .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
      .min()
      .unwrap_or(0);
   lines
      .iter()
      // Only a blank line can be shorter than the indent.
      .map(|line| line.get(indent..).unwrap_or_default())
      .collect::<Vec<_>>()
      .join("\n")
}

struct Unindent;

#[sunbird_sdk::plugin(
   grants: [messages],
   description: "Removes extra indentation from code blocks you send.",
   version: "0.2.0",
   author: "V",
   platform: "desktop",
)]
impl Plugin for Unindent {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let block = Regex::new(r"(```[^\n`]*\n)([\s\S]*?)(```)", "g");
      let out = block.replace(&text, |found| {
         let part = |at| found.group(at).unwrap_or_default();
         Some(format!("{}{}{}", part(1), dedent(part(2)), part(3)))
      });
      if out == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(out)
      }
   }
}
