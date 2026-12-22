// Original authors: creations (209830981060788225), thororen
// (848339671629299742)
//
// ChannelBadges for Pandacord, a port of ChannelBadges
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/channelBadges
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   items,
   truthy,
};
use sunbird::plugin::{
   gateway::Payload,
   host::defer,
   json::Value,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Mark {
   #[choice(value = "PRIVATE", label = "Private channels")]
   Private,
   #[choice(value = "18+", label = "Age-restricted channels")]
   Adult,
   #[choice(value = "SLOW", label = "Channels with slow mode")]
   Slow,
   #[choice(value = "NEWS", label = "Announcement channels")]
   News,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "which", title = "Mark these", default = [Mark::Private, Mark::Adult])]
   which: Vec<Mark>,
}

const VIEW: u64 = 1 << 10;
/// The number Discord gives an announcement channel.
const NEWS: u64 = 5;
const GRAY: u32 = 0xFF94_9BA4;

thread_local! {
   static MARKS: RefCell<HashMap<u64, Vec<Mark>>> = RefCell::default();
   static DECORATOR: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

fn redraw(channel: Option<u64>) {
   DECORATOR.with_borrow(|decorator| {
      if let Some(decorator) = decorator {
         decorator.invalidate(channel);
      }
   });
}

fn sort(channel: &Value, server: u64) -> Option<u64> {
   let id = base::id(channel, "id")?;
   let private = items(channel, "permission_overwrites").iter().any(|rule| {
      base::id(rule, "id") == Some(server)
         && base::id(rule, "deny").is_some_and(|deny| deny & VIEW != 0)
   });
   let marks = [
      (private, Mark::Private),
      (truthy(channel, "nsfw"), Mark::Adult),
      (
         base::id(channel, "rate_limit_per_user").unwrap_or(0) > 0,
         Mark::Slow,
      ),
      (base::id(channel, "type") == Some(NEWS), Mark::News),
   ];
   let marks = marks
      .into_iter()
      .filter_map(|(on, mark)| on.then_some(mark))
      .collect();
   MARKS.with_borrow_mut(|known| known.insert(id, marks));
   Some(id)
}

struct ChannelBadges;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway],
   description: "Marks private, age-restricted and slow channels in the channel list.",
   version: "0.2.0",
   author: "creations, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ChannelBadges {
   async fn init() -> Result<(), String> {
      DECORATOR.set(Some(decorate(0, Decoration::ChannelEnd.name(), 0)?));
      events::on(0_u32, Event::ChannelCreate.name())?;
      events::on(0_u32, Event::ChannelUpdate.name())?;
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      let query =
         "SELECT k, CAST(v AS TEXT) FROM channels WHERE k NOT LIKE '00000000000000000000:%'";
      for row in stores::rows(query, &[]).await {
         if let [key, channel] = row.as_slice()
            && let Some((server, _)) = stores::text(key).and_then(|key| key.split_once(':'))
            && let (Ok(server), Some(channel)) = (server.parse(), stores::json(channel))
         {
            sort(&channel, server);
         }
      }
      redraw(None);
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      redraw(None);
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      if let Some(server) = payload.guild() {
         redraw(sort(&payload.json(), server));
      }
   }

   fn render(_tag: u32, id: u64) -> Option<Rendered> {
      let wanted = Options::load().which;
      let text = MARKS.with_borrow(|marks| {
         marks
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|mark| wanted.contains(mark))
            .map(|mark| mark.as_str())
            .collect::<Vec<_>>()
            .join(" ")
      });
      (!text.is_empty()).then(|| {
         Rendered {
            pieces: vec![Piece {
               text,
               color: Some(GRAY),
               icons: Vec::new(),
            }],
            tint:   None,
         }
      })
   }
}
