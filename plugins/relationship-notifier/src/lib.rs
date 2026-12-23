// Original authors: nick (347884694408265729)
//
// RelationshipNotifier for Pandacord, a port of RelationshipNotifier
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/relationshipNotifier
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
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
   collections::{
      HashMap,
      HashSet,
   },
};

use base::{
   keep,
   name_of,
   truthy,
};
use exports::sunbird::plugin::discord_write_handler::RequestVerdict;
use sunbird::plugin::{
   discord::{
      Endpoint,
      Method,
      Pattern,
      Request,
      Route,
   },
   discord_write::intercept_requests,
   entities::Body,
   gateway::Payload,
   host::defer,
   ui::notify,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "friends", title = "Friends", default = true)]
   friends: bool,
   #[setting(key = "servers", title = "Servers", default = true)]
   servers: bool,
   #[setting(key = "groups", title = "Group chats", default = true)]
   groups:  bool,
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Asked,
   FriendAdded,
   FriendRemoved,
   ServerAdded,
   ServerRemoved,
   ChannelAdded,
   ChannelRemoved,
}

/// Discord's numbers for a friend, someone you blocked, and a group chat.
const FRIEND: u64 = 1;
const BLOCKED: u64 = 2;
const GROUP: u64 = 3;

const FRIENDS: &str = "SELECT u.k, coalesce(json_extract(CAST(u.v AS TEXT), '$.global_name'), \
                       json_extract(CAST(u.v AS TEXT), '$.username')) FROM users u JOIN \
                       relationships r ON r.k = u.k WHERE json_extract(CAST(r.v AS TEXT), \
                       '$.type') = 1";
const SERVERS: &str = "SELECT k, json_extract(CAST(v AS TEXT), '$.properties.name') FROM guilds";
const GROUPS: &str = "SELECT k, coalesce(json_extract(CAST(v AS TEXT), '$.name'), 'a group chat') \
                      FROM channels WHERE json_extract(CAST(v AS TEXT), '$.type') = 3";

thread_local! {
   /// Names to show once someone is gone.
   static NAMES: RefCell<HashMap<u64, String>> = RefCell::default();
   /// What you removed or left yourself, which needs no notice.
   static MINE: RefCell<HashSet<u64>> = RefCell::default();
}

fn learn(id: u64, name: String) {
   NAMES.with_borrow_mut(|names| names.insert(id, name));
}

/// Forgets `id` and, unless you did it, says so with its name or `unnamed`.
fn tell(on: bool, id: u64, unnamed: &str, title: impl Fn(&str) -> String) {
   let name = NAMES.with_borrow_mut(|names| names.remove(&id));
   let mine = MINE.with_borrow_mut(|mine| mine.remove(&id));
   if on && !mine {
      notify(&title(name.as_deref().unwrap_or(unnamed)), None, true);
   }
}

struct RelationshipNotifier;

#[sunbird_sdk::plugin(
   settings: Options, tags: Hook, grants: [gateway, discord_write],
   description: "Tells you when a friend, server or group chat removes you while Discord is open.",
   version: "0.2.0",
   author: "nick",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for RelationshipNotifier {
   async fn init() -> Result<(), String> {
      let routes = [
         ("/users/@me/relationships/", Method::Delete),
         ("/users/@me/relationships/", Method::Put),
         ("/users/@me/guilds/", Method::Delete),
         ("/guilds/", Method::Delete),
         ("/channels/", Method::Delete),
      ];
      for (prefix, method) in routes {
         keep(intercept_requests(Hook::Asked.into(), &Route {
            method:   Some(method),
            endpoint: Endpoint::Path(Pattern {
               prefix: prefix.to_owned(),
               suffix: None,
            }),
         }));
      }
      events::on(Hook::FriendAdded, Event::RelationshipAdd.name())?;
      events::on(Hook::FriendRemoved, Event::RelationshipRemove.name())?;
      events::on(Hook::ServerAdded, Event::GuildCreate.name())?;
      events::on(Hook::ServerRemoved, Event::GuildDelete.name())?;
      events::on(Hook::ChannelAdded, Event::ChannelCreate.name())?;
      events::on(Hook::ChannelRemoved, Event::ChannelDelete.name())?;
      defer(Hook::Asked.into(), 0);
      Ok(())
   }

   async fn deferred(_tag: Hook, _id: u64) {
      for query in [FRIENDS, SERVERS, GROUPS] {
         for row in stores::rows(query, &[]).await {
            if let [key, name] = row.as_slice()
               && let (Some(key), Some(name)) = (stores::text(key), stores::text(name))
               && let Some(Ok(id)) = key.rsplit(':').next().map(str::parse)
            {
               learn(id, name.to_owned());
            }
         }
      }
   }

   fn discord_request(_tag: Hook, request: Request, body: &Body) -> RequestVerdict {
      let path = request.path.split('?').next().unwrap_or_default();
      let gone = path
         .strip_prefix("/users/@me")
         .unwrap_or(path)
         .split_once('/')
         .and_then(|(_, rest)| rest.split_once('/'))
         .and_then(|(_, id)| id.parse().ok());
      // Blocking a friend ends the friendship. The other PUTs ask for one or
      // accept one.
      let blocks = || body.json().and_then(|json| base::id(&json, "type")) == Some(BLOCKED);
      if let Some(gone) = gone
         && (request.method != Method::Put || blocks())
      {
         MINE.with_borrow_mut(|mine| mine.insert(gone));
      }
      RequestVerdict::Keep
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      let Some(id) = base::id(&json, "id") else {
         return;
      };
      let options = Options::load();
      let kind = base::id(&json, "type");
      match tag {
         Hook::FriendAdded if kind == Some(FRIEND) => {
            if let Some(name) = json.get("user").and_then(|user| name_of(&user)) {
               learn(id, name);
            }
            MINE.with_borrow_mut(|mine| mine.remove(&id));
         },
         Hook::FriendRemoved if kind == Some(FRIEND) => {
            tell(options.friends, id, "Someone", |name| {
               format!("{name} removed you as a friend")
            });
         },
         // The others are requests and blocks.
         Hook::FriendRemoved => {
            MINE.with_borrow_mut(|mine| mine.remove(&id));
         },
         Hook::ServerAdded => {
            let properties = json.get("properties");
            let name =
               base::text(&json, "name").or_else(|| base::text(properties.as_ref()?, "name"));
            if let Some(name) = name {
               learn(id, name);
            }
         },
         // An outage looks the same but says so.
         Hook::ServerRemoved if !truthy(&json, "unavailable") => {
            tell(options.servers, id, "a server", |name| {
               format!("You are no longer in {name}")
            });
         },
         Hook::ChannelAdded if kind == Some(GROUP) => {
            learn(
               id,
               base::text(&json, "name").unwrap_or_else(|| "a group chat".to_owned()),
            );
         },
         Hook::ChannelRemoved if kind == Some(GROUP) => {
            tell(options.groups, id, "a group chat", |name| {
               format!("You were removed from {name}")
            });
         },
         _ => {},
      }
   }
}
