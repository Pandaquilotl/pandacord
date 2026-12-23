// Original authors: i am me (984392761929256980), thororen (848339671629299742)
//
// BetterInvites for Pandacord, a port of BetterInvites
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterInvites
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   Regex,
   items,
   message_row,
   name_of,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   entities::Message,
   json::Value,
   types::Place,
   ui::toast,
};

fn code(message: &Message) -> Option<String> {
   let invite = Regex::new(
      r"(?:discord\.gg|discord(?:app)?\.com\/invite)\/([\w-]+)",
      "i",
   );
   Some(invite.first(&message.content()?)?.group(1)?.to_owned())
}

fn describe(invite: &Value, server: Option<&Value>) -> String {
   let mut lines = Vec::new();
   lines.extend(server.and_then(|server| base::text(server, "description")));
   if let Some(members) = base::id(invite, "approximate_member_count") {
      let online = base::id(invite, "approximate_presence_count").unwrap_or(0);
      lines.push(format!("Members: {members}, {online} online"));
   }
   let inviter = invite.get("inviter").and_then(|inviter| {
      let username = base::text(&inviter, "username")?;
      let name = name_of(&inviter)?;
      Some(format!(
         "{name} (@{username}, {})",
         base::id(&inviter, "id")?
      ))
   });
   lines.push(format!(
      "Invited by: {}",
      inviter.as_deref().unwrap_or("unknown")
   ));
   let end = base::text(invite, "expires_at").and_then(|at| time::parse(&at));
   lines.push(format!(
      "Runs out: {}",
      end.map_or_else(|| "never".to_owned(), |at| time::Date::local(at).full())
   ));
   let marks = server
      .map(|server| items(server, "features"))
      .unwrap_or_default()
      .iter()
      .filter_map(|feature| feature.text())
      .filter(|name| ["VERIFIED", "PARTNERED", "DISCOVERABLE"].contains(&name.as_str()))
      .collect::<Vec<_>>();
   if !marks.is_empty() {
      lines.push(format!("Server is: {}", marks.join(", ").to_lowercase()));
   }
   lines.join("\n")
}

struct BetterInvites;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Shows who made a server invite, when it runs out and how big the server is.",
   version: "0.2.0",
   author: "i am me, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for BetterInvites {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "About This Invite", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      code(message).is_some()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let Some(code) = code(message) else {
         return;
      };
      let path = format!("/invites/{code}?with_counts=true&with_expiration=true");
      let invite = match discord::read(&path).await {
         Ok(invite) => invite,
         Err(404) => return toast("This invite does not work anymore"),
         Err(_) => return toast("Could not load the invite"),
      };
      let server = invite.get("guild");
      let name = server
         .as_ref()
         .and_then(|server| base::text(server, "name"));
      let text = describe(&invite, server.as_ref());
      sheet::show(name.as_deref().unwrap_or("Invite"), &text, false);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
