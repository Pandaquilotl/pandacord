// Original authors: Sqaaakoi (259558259491340288), thororen
// (848339671629299742), verticalsync. (1207087393929171095), Moxxie
// (712653921692155965), fres (843448897737064448), Amy (603229858612510720)
//
// VoiceChannelLog for Pandacord, a port of VoiceChannelLog
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceChannelLog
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use std::{
   cell::RefCell,
   collections::{
      HashMap,
      HashSet,
      VecDeque,
   },
};

use base::{
   menu_row,
   name_of,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   gateway::Payload,
   host::{
      defer,
      now,
   },
   json::Value,
   types::Place,
   ui::MenuTarget,
};
use sunbird_sdk::Event;
use time::Date;

#[derive(Default)]
struct Log {
   /// Newest first.
   lines:  HashMap<u64, VecDeque<String>>,
   /// Where each person is, by server and user.
   places: HashMap<(Option<u64>, u64), u64>,
   voice:  HashSet<u64>,
}

thread_local! {
   static LOG: RefCell<Log> = RefCell::default();
}

/// Voice channels and stages.
const VOICE: &str =
   "SELECT k FROM channels WHERE json_extract(CAST(v AS TEXT), '$.type') IN (2, 13)";

fn write(channel: u64, text: &str) {
   let at = Date::local(now());
   LOG.with_borrow_mut(|log| {
      let lines = log.lines.entry(channel).or_default();
      lines.push_front(format!("{}:{:02}  {text}", at.clock(), at.second));
      lines.truncate(200);
      log.voice.insert(channel);
   });
}

/// The name in a voice state, which leaves it out at times.
fn named(state: &Value) -> Option<String> {
   let member = state.get("member")?;
   base::text(&member, "nick").or_else(|| name_of(&member.get("user")?))
}

struct VoiceChannelLog;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Keeps a list of who joined and left voice channels while Discord is open.",
   version: "0.2.0",
   author: "Sqaaakoi, thororen, verticalsync., Moxxie, fres, Amy",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for VoiceChannelLog {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::VoiceStateUpdate.name())?;
      menu_row(0_u32, MenuTarget::Channel, "Voice Log", true)?;
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      let found = stores::rows(VOICE, &[]).await;
      let channels = found.iter().filter_map(|row| {
         let (_, channel) = stores::text(row.first()?)?.split_once(':')?;
         channel.parse::<u64>().ok()
      });
      LOG.with_borrow_mut(|log| log.voice.extend(channels));
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let state = payload.json();
      let Some(user) = base::id(&state, "user_id") else {
         return;
      };
      let (channel, key) = (
         base::id(&state, "channel_id"),
         (base::id(&state, "guild_id"), user),
      );
      let before = LOG.with_borrow_mut(|log| {
         match channel {
            Some(channel) => log.places.insert(key, channel),
            None => log.places.remove(&key),
         }
      });
      if before == channel {
         return;
      }
      let name = match named(&state) {
         Some(name) => name,
         None => {
            stores::usernames(&[user])
               .await
               .remove(&user)
               .unwrap_or_else(|| user.to_string())
         },
      };
      if let Some(before) = before {
         write(before, &format!("{name} left"));
      }
      if let Some(channel) = channel {
         // Someone who was here before Discord opened shows up at their first
         // change, like a mute.
         let how = if before.is_some() {
            "joined from another channel"
         } else {
            "is here"
         };
         write(channel, &format!("{name} {how}"));
      }
   }

   fn menu_action_visible(_tag: u32, _target: MenuTarget, channel: u64) -> bool {
      LOG.with_borrow(|log| log.voice.contains(&channel))
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, channel: u64) {
      let text = LOG.with_borrow(|log| {
         let lines = log.lines.get(&channel)?;
         Some(
            lines
               .iter()
               .map(String::as_str)
               .collect::<Vec<_>>()
               .join("\n"),
         )
      });
      let text = text.as_deref().unwrap_or("Nothing happened here yet.");
      sheet::show("Voice log, newest first", text, false);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
