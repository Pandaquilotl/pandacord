// Original authors: Inbestigator (761777382041714690)
//
// BypassStatus for Pandacord, a port of BypassStatus
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/bypassStatus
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

use std::cell::RefCell;

use base::{
   cut,
   items,
   lists,
   name_of,
   truthy,
};
use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   json::Value,
   ui::notify_link,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "people",
      title = "People",
      description = "User IDs, one per line. You hear about all of their DMs and pings.",
      default = "",
      multiline
   )]
   people:   String,
   #[setting(
      key = "channels",
      title = "Channels",
      description = "Channel IDs, one per line. You hear about every message.",
      default = "",
      multiline
   )]
   channels: String,
   #[setting(
      key = "servers",
      title = "Servers",
      description = "Server IDs, one per line. You hear about messages that ping you.",
      default = "",
      multiline
   )]
   servers:  String,
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Ready,
   Sessions,
   Created,
}

thread_local! {
   /// Your status, `None` until Discord says.
   static STATUS: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn read(sessions: &[Value]) {
   let all = sessions
      .iter()
      .find(|session| base::text(session, "session_id").as_deref() == Some("all"));
   if let Some(status) = all
      .or(sessions.first())
      .and_then(|session| base::text(session, "status"))
   {
      STATUS.set(Some(status));
   }
}

fn tell(message: &Value, payload: &Payload) -> Option<()> {
   // On any other status Discord tells you itself.
   if STATUS.with_borrow(|status| status.as_ref().is_some_and(|status| status != "dnd")) {
      return None;
   }
   let me = current_user()?;
   let author = message.get("author")?;
   let (writer, channel, id) = (payload.author()?, payload.channel()?, payload.id()?);
   if writer == me {
      return None;
   }
   let pinged = truthy(message, "mention_everyone")
      || items(message, "mentions")
         .iter()
         .any(|user| base::id(user, "id") == Some(me));
   let options = Options::load();
   let server = payload.guild();
   let wanted = lists(&options.channels, channel)
      || (lists(&options.people, writer) && (server.is_none() || pinged))
      || (pinged && server.is_some_and(|server| lists(&options.servers, server)));
   if wanted {
      let content = payload.content().unwrap_or_default();
      let body = if content.is_empty() {
         "(no text)"
      } else {
         cut(&content, 200)
      };
      let place = server.map_or_else(|| "@me".to_owned(), |server| server.to_string());
      notify_link(
         &name_of(&author)?,
         Some(body),
         false,
         &format!("discord://-/channels/{place}/{channel}/{id}"),
      );
   }
   Some(())
}

struct BypassStatus;

#[sunbird_sdk::plugin(
   settings: Options, tags: Hook, grants: [gateway],
   description: "Still tells you about chosen people, channels and servers while you are on Do Not Disturb.",
   version: "0.2.0",
   author: "Inbestigator",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for BypassStatus {
   async fn init() -> Result<(), String> {
      events::on(Hook::Ready, Event::Ready.name())?;
      events::on(Hook::Sessions, "SESSIONS_REPLACE")?;
      events::on(Hook::Created, Event::MessageCreate.name())
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      match tag {
         Hook::Ready => read(&items(&json, "sessions")),
         Hook::Sessions => read(&json.items()),
         Hook::Created => {
            tell(&json, payload);
         },
      }
   }
}
