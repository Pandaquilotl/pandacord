// Original authors: Nuckyz (235834946571337729), V (343383572805058560)
//
// PermissionsViewer for Pandacord, a port of PermissionsViewer
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/permissionsViewer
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::{
   items,
   pad,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   commands::{
      CommandOption,
      Invocation,
      OptionKind,
      OptionValue,
      Outcome,
   },
   host::current_user,
   json::Value,
   types::Place,
};

/// What each permission is called, and its bit.
const NAMES: [(&str, u32); 36] = [
   ("Administrator", 3),
   ("View channel", 10),
   ("Manage channels", 4),
   ("Manage roles", 28),
   ("Manage server", 5),
   ("Manage expressions", 30),
   ("View audit log", 7),
   ("Manage webhooks", 29),
   ("Create invite", 0),
   ("Change nickname", 26),
   ("Manage nicknames", 27),
   ("Kick members", 1),
   ("Ban members", 2),
   ("Time out members", 40),
   ("Send messages", 11),
   ("Send messages in threads", 38),
   ("Create public threads", 35),
   ("Create private threads", 36),
   ("Embed links", 14),
   ("Attach files", 15),
   ("Add reactions", 6),
   ("Use external emojis", 18),
   ("Use external stickers", 37),
   ("Mention everyone", 17),
   ("Manage messages", 13),
   ("Manage threads", 34),
   ("Read message history", 16),
   ("Use app commands", 31),
   ("Connect to voice", 20),
   ("Speak in voice", 21),
   ("Share video", 9),
   ("Priority speaker", 8),
   ("Mute members", 22),
   ("Deafen members", 23),
   ("Move members", 24),
   ("Manage events", 33),
];
const ADMIN: u64 = 1 << 3;

struct Role {
   id:   u64,
   name: String,
   may:  u64,
}

/// The names of the `roles` that have one of the permissions `bit`.
fn givers(roles: &[Role], bit: u64) -> String {
   roles
      .iter()
      .filter(|role| role.may & bit != 0)
      .map(|role| role.name.as_str())
      .collect::<Vec<_>>()
      .join(", ")
}

/// What `may` leaves once the rules in `place` that `counts` picks applied
/// together.
fn apply(may: u64, place: &[Value], counts: impl Fn(u64) -> bool) -> u64 {
   let rules = place
      .iter()
      .filter(|rule| base::id(rule, "id").is_some_and(&counts))
      .collect::<Vec<_>>();
   let all = |key| {
      rules
         .iter()
         .filter_map(|rule| base::id(rule, key))
         .fold(0, |all, bits| all | bits)
   };
   may & !all("deny") | all("allow")
}

fn describe(may: u64, roles: &[Role]) -> String {
   let (mut can, mut cannot) = (Vec::new(), Vec::new());
   for (name, at) in NAMES {
      let givers = givers(roles, 1 << at);
      if may & (1 << at) != 0 {
         let from = if givers.is_empty() {
            "this channel's rules"
         } else {
            &givers
         };
         can.push(format!("{name} ({from})"));
      } else if givers.is_empty() {
         cannot.push(name.to_owned());
      } else {
         cannot.push(format!("{name} (taken away in this channel)"));
      }
   }
   let list = |lines: Vec<String>| {
      if lines.is_empty() {
         "nothing".to_owned()
      } else {
         lines.join("\n")
      }
   };
   format!("May:\n{}\n\nMay not:\n{}", list(can), list(cannot))
}

async fn look(channel: u64, user: u64) -> Option<String> {
   let server = stores::server_of(channel).await?;
   let guild = stores::read("guilds", &pad(server)).await?;
   let known = stores::read("members", &format!("{}:{}", pad(server), pad(user))).await;
   let member = match known {
      Some(member) => member,
      None => {
         match discord::read(&format!("/guilds/{server}/members/{user}")).await {
            Ok(member) => member,
            Err(_) => return Some("They are not in this server.".to_owned()),
         }
      },
   };
   let held = items(&member, "roles")
      .iter()
      .filter_map(|role| role.unsigned())
      .collect::<Vec<_>>();
   let roles = items(&guild, "roles")
      .iter()
      .filter_map(|role| {
         Some(Role {
            id:   base::id(role, "id")?,
            name: base::text(role, "name")?,
            may:  base::id(role, "permissions")?,
         })
      })
      .filter(|role| role.id == server || held.contains(&role.id))
      .collect::<Vec<_>>();
   let properties = guild.get("properties");
   if properties.and_then(|properties| base::id(&properties, "owner_id")) == Some(user) {
      return Some("They own this server, so they may do everything.".to_owned());
   }
   let may = roles.iter().fold(0, |all, role| all | role.may);
   if may & ADMIN != 0 {
      return Some(format!(
         "They may do everything, as an administrator ({}).",
         givers(&roles, ADMIN)
      ));
   }
   let read =
      async |channel| stores::read("channels", &format!("{}:{}", pad(server), pad(channel))).await;
   let mut place = read(channel).await?;
   // A thread has no rules of its own and follows its channel's.
   if matches!(base::id(&place, "type"), Some(10..=12)) {
      place = read(base::id(&place, "parent_id")?).await?;
   }
   // Everyone's rules come first, then those of all roles together, then the
   // person's.
   let rules = items(&place, "permission_overwrites");
   let may = apply(may, &rules, |id| id == server);
   let may = apply(may, &rules, |id| id != server && held.contains(&id));
   Some(describe(apply(may, &rules, |id| id == user), &roles))
}

struct PermissionsViewer;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_read],
   description: "Shows what someone may do in a channel, and which roles allow it, with /permissions.",
   version: "0.2.0",
   author: "Nuckyz, V",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for PermissionsViewer {
   async fn init() -> Result<(), String> {
      let user = CommandOption {
         kind: OptionKind::User,
         ..slash::typed("user", "Who to look up, you if left out", false)
      };
      slash::add(
         0_u32,
         "permissions",
         "Shows what someone may do in this channel",
         vec![user],
      )
   }

   async fn invoked(_tag: u32, invocation: Invocation, place: Place) -> Outcome {
      let user = invocation.arguments.iter().find_map(|argument| {
         match argument.value {
            OptionValue::User(user) => Some(user),
            _ => None,
         }
      });
      if let (Some(user), Some(channel)) = (user.or_else(current_user), place.channel) {
         let text = look(channel, user).await;
         let text = text.as_deref().unwrap_or("This works only in a server.");
         sheet::show("Permissions here", text, false);
      }
      Outcome::None
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
