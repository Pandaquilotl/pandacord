// Original authors: Samwich (976176454511509554), KamiRu (819191621676695563)
//
// ClientSideBlock for Pandacord, a port of ClientSideBlock
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/clientSideBlock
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
#[path = "../../shared/rewrites.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod rewrites;

use base::lists;
use exports::sunbird::plugin::rewrite_handler::Verdict;
use sunbird::plugin::{
   discord::{
      Request,
      Response,
   },
   entities::Body,
   gateway::Payload,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "users",
      title = "User IDs to hide",
      description = "One user ID per line or separated by commas. Turn on Developer Mode in \
                     Discord's settings to copy an ID.",
      default = "",
      multiline
   )]
   users: String,
}

struct ClientSideBlock;

#[sunbird_sdk::plugin(
   settings: Options, grants: [rewrite, discord_write],
   description: "Hides messages from people you choose, on this device only, without blocking them on Discord.",
   version: "0.2.0",
   author: "Samwich, KamiRu",
   platform: "desktop",
)]
impl Plugin for ClientSideBlock {
   async fn init() -> Result<(), String> {
      rewrites::before(0_u32, Event::MessageCreate)?;
      rewrites::before(0_u32, Event::MessageUpdate)?;
      rewrites::history(0_u32);
      Ok(())
   }

   fn rewrite(_tag: u32, payload: &Payload) -> Verdict {
      match payload.author() {
         Some(author) if lists(&Options::load().users, author) => Verdict::Drop,
         _ => Verdict::Keep,
      }
   }

   async fn discord_rewrite_response(
      _tag: u32,
      _request: Request,
      _status: u16,
      body: &Body,
   ) -> Option<Response> {
      let users = Options::load().users;
      for message in body.messages() {
         let author = message.author().and_then(|author| author.id());
         if author.is_some_and(|author| lists(&users, author)) {
            // Discord counts how many messages it got, so they keep their
            // place.
            let json = message.json();
            json.set("content", r#""*Hidden by client-side-block*""#);
            for list in ["embeds", "attachments", "sticker_items"] {
               json.set(list, "[]");
            }
         }
      }
      None
   }
}
