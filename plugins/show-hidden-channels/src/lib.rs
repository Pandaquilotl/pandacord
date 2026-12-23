// Original authors: BigDuck (1024588272623681609), Average React Enjoyer
// (1004904120056029256), D3SOX (201052085641281538), V (343383572805058560),
// Nuckyz (235834946571337729), Nickyux (427146305651998721), rini
//
// ShowHiddenChannels for Pandacord, a port of ShowHiddenChannels
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/showHiddenChannels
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

#[path = "../../shared/access.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod access;
#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   Regex,
   cut,
   items,
   made_at,
   menu_row,
   pad,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   host::current_user,
   json::Value,
   types::Place,
   ui::{
      MenuTarget,
      toast,
   },
};
use time::Date;

const VIEW: u64 = 1 << 10;

const CHANNELS: &str = "SELECT CAST(c.v AS TEXT), CAST(t.v AS TEXT) FROM channels c LEFT JOIN \
                        channel_topics t ON t.k = c.k WHERE c.k LIKE ?";

/// The channels of `server` that `user` can't see, each with its topic, or
/// `None` while Discord hasn't loaded the server.
async fn hidden(server: u64, user: u64) -> Option<Vec<(Value, String)>> {
   let guild = stores::read("guilds", &pad(server)).await?;
   let member = stores::read("members", &format!("{}:{}", pad(server), pad(user))).await?;
   let held = items(&member, "roles")
      .iter()
      .filter_map(|role| role.unsigned())
      .collect::<Vec<_>>();
   let may = items(&guild, "roles")
      .iter()
      .filter(|role| base::id(role, "id").is_some_and(|id| id == server || held.contains(&id)))
      .filter_map(|role| base::id(role, "permissions"))
      .fold(0, |all, bits| all | bits);
   let owner = guild
      .get("properties")
      .and_then(|properties| base::id(&properties, "owner_id"));
   if owner == Some(user) || may & access::ADMIN != 0 {
      return Some(Vec::new());
   }
   let mut channels = stores::rows(CHANNELS, &[&format!("{}:%", pad(server))])
      .await
      .iter()
      .filter_map(|row| {
         let topic = row.get(1).and_then(stores::text).unwrap_or_default();
         Some((stores::json(row.first()?)?, topic.to_owned()))
      })
      // Categories, and threads, which follow their channel.
      .filter(|(channel, _)| !matches!(base::id(channel, "type"), Some(4 | 10..=12)))
      .filter(|(channel, _)| access::within(may, channel, server, &held, user) & VIEW == 0)
      .collect::<Vec<_>>();
   channels.sort_by_key(|(channel, _)| base::id(channel, "position").unwrap_or(0));
   Some(channels)
}

fn describe(channel: &Value, topic: &str) -> String {
   let kind = match base::id(channel, "type") {
      Some(2) => "voice ",
      Some(5) => "news ",
      Some(13) => "stage ",
      Some(15) => "forum ",
      Some(16) => "media ",
      _ => "",
   };
   let topic = Regex::new(r"\s+", "g").swap(topic, " ");
   let topic = Some(cut(&topic, 200).to_owned()).filter(|topic| !topic.is_empty());
   let last = base::id(channel, "last_message_id")
      .map(|id| format!("last message {}", Date::local(made_at(id)).day()));
   let about = topic.into_iter().chain(last).collect::<Vec<_>>();
   let name = base::text(channel, "name").unwrap_or_default();
   if about.is_empty() {
      format!("{kind}#{name}")
   } else {
      format!("{kind}#{name}\n    {}", about.join(" | "))
   }
}

struct ShowHiddenChannels;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Lists a server's channels that you cannot open, with their topics. Their messages stay hidden.",
   version: "0.2.0",
   author: "BigDuck, Average React Enjoyer, D3SOX, V, Nuckyz, Nickyux, rini",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ShowHiddenChannels {
   async fn init() -> Result<(), String> {
      menu_row(0_u32, MenuTarget::Guild, "Hidden Channels", false)
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, server: u64) {
      let Some(user) = current_user() else {
         return;
      };
      let Some(channels) = hidden(server, user).await else {
         return toast("Discord has not loaded this server yet");
      };
      if channels.is_empty() {
         return toast("You can see every channel here");
      }
      let lines = channels
         .iter()
         .map(|(channel, topic)| describe(channel, topic))
         .collect::<Vec<_>>();
      sheet::show(
         &base::count(channels.len(), "hidden channel"),
         &lines.join("\n"),
         false,
      );
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
