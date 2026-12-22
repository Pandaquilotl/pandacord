// Original authors: Crxa (711604934201704469)
//
// LastActive for Pandacord, a port of LastActive
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/lastActive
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::{
   items,
   menu_row,
   message_row,
};
use sunbird::plugin::{
   entities::Message,
   host::current_user,
   ui::{
      MenuTarget,
      toast,
   },
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Theirs,
   Mine,
}

async fn jump(channel: u64, user: u64) {
   let place = match stores::server_of(channel).await {
      Some(server) => format!("/guilds/{server}/messages/search?channel_id={channel}&"),
      None => format!("/channels/{channel}/messages/search?"),
   };
   let path = format!("{place}author_id={user}&sort_by=timestamp&sort_order=desc");
   let Ok(answer) = discord::read(&path).await else {
      return toast("Could not search this channel");
   };
   // Discord answers without messages while it still prepares a channel for
   // searching.
   if answer.get("messages").is_none() {
      return toast("Discord is getting the search ready. Try again in a moment.");
   }
   let last = items(&answer, "messages")
      .iter()
      .flat_map(|around| around.items())
      .find(|message| {
         message
            .get("author")
            .and_then(|author| base::id(&author, "id"))
            == Some(user)
      })
      .and_then(|message| Some((base::id(&message, "channel_id")?, base::id(&message, "id")?)));
   match last {
      Some((channel, message)) => stores::jump(channel, message).await,
      None => toast("No messages found"),
   }
}

struct LastActive;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway, discord_read],
   description: "Jumps to the last message you or someone else sent in a channel.",
   version: "0.2.0",
   author: "Crxa",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for LastActive {
   async fn init() -> Result<(), String> {
      message_row(Hook::Theirs, "Jump to Their Last Message", true)?;
      menu_row(
         Hook::Mine,
         MenuTarget::Channel,
         "Jump to My Last Message",
         false,
      )
   }

   fn action_visible(_tag: Hook, message: &Message) -> bool {
      base::id(&message.json(), "webhook_id").is_none()
   }

   async fn message_action(_tag: Hook, _child: Option<u32>, message: &Message) {
      let author = message.author().and_then(|author| author.id());
      if let (Some(channel), Some(author)) = (message.channel(), author) {
         jump(channel, author).await;
      }
   }

   async fn menu_action(_tag: Hook, _child: Option<u32>, _target: MenuTarget, channel: u64) {
      if let Some(me) = current_user() {
         jump(channel, me).await;
      }
   }
}
