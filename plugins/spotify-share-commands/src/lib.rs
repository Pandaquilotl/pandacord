// Original authors: katlyn (250322741406859265)
//
// SpotifyShareCommands for Pandacord, a port of SpotifyShareCommands
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/spotifyShareCommands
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
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;

use std::cell::RefCell;

use base::{
   items,
   keep,
};
use exports::sunbird::plugin::gateway_send_handler::Verdict as FrameVerdict;
use sunbird::plugin::{
   commands::Outcome,
   json::Value,
   types::Place,
};
use sunbird_sdk::SendOp;

thread_local! {
   /// The id of the song you listen to.
   static PLAYING: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The number Discord gives an activity that is listening to something.
const LISTENING: u64 = 2;

struct SpotifyShareCommands;

#[sunbird_sdk::plugin(
   grants: [gateway_send],
   description: "Shares the song you are listening to on Spotify with /track.",
   version: "0.2.0",
   author: "katlyn",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for SpotifyShareCommands {
   async fn init() -> Result<(), String> {
      keep(sunbird::plugin::gateway_send::intercept(
         0,
         SendOp::PresenceUpdate.op(),
      )?);
      slash::add(
         0_u32,
         "track",
         "Sends a link to the song you are listening to on Spotify",
         Vec::new(),
      )
   }

   // What you listen to is part of the status Discord sends, so it is read from
   // there.
   fn gateway_send(_tag: u32, _op: u32, presence: String) -> FrameVerdict {
      let song = Value::parse(&presence).and_then(|presence| {
         items(&presence, "activities")
            .iter()
            .filter(|activity| base::id(activity, "type") == Some(LISTENING))
            .find_map(|activity| base::text(activity, "sync_id"))
      });
      PLAYING.set(song);
      FrameVerdict::Keep
   }

   async fn command(_tag: u32, _args: String, _place: Place) -> Outcome {
      PLAYING.with_borrow(|song| {
         song.as_ref().map_or_else(
            || {
               Outcome::Reply(
                  "Discord does not show a Spotify song for you right now. It may take until the \
                   next song."
                     .to_owned(),
               )
            },
            |song| Outcome::Send(format!("https://open.spotify.com/track/{song}")),
         )
      })
   }
}
