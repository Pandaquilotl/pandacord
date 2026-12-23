// Original authors: kemo (715746190813298788), sunnie (406028027768733696),
// Nuckyz (235834946571337729), V (343383572805058560)
//
// PlatformIndicators for Pandacord, a port of PlatformIndicators
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/platformIndicators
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::items;
use sunbird::plugin::{
   gateway::Payload,
   json::Value,
   ui::{
      Decorator,
      Glyph,
      GlyphArt,
      Piece,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
};

const COLORS: [(&str, u32); 3] = [
   ("online", 0xFF23_A55A),
   ("idle", 0xFFF0_B232),
   ("dnd", 0xFFF2_3F43),
];

/// A device's name on the gateway, its name here, and the shape of its icon.
const DEVICES: [(&str, &str, &str); 3] = [
   (
      "desktop",
      "PC",
      "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-6v2h3v2H7v-2h3v-2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 \
       2-2zm0 2v10h16V5z",
   ),
   (
      "mobile",
      "phone",
      "M8 1h8a2 2 0 0 1 2 2v18a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V3a2 2 0 0 1 2-2zm0 3v14h8V4zm3 \
       15v2h2v-2z",
   ),
   (
      "web",
      "web",
      "M3 4h18a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm0 5v9h18V9z",
   ),
];

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Devices,
   Changed,
   Started,
}

thread_local! {
   /// The color of each device someone is on, `None` for one they are not.
   static SEEN: RefCell<HashMap<u64, [Option<u32>; 3]>> = RefCell::default();
   static DECORATORS: RefCell<Vec<Decorator>> = const { RefCell::new(Vec::new()) };
}

fn take(presence: &Value) {
   let user = presence
      .get("user")
      .and_then(|user| base::id(&user, "id"))
      .or_else(|| base::id(presence, "user_id"));
   let Some(user) = user else {
      return;
   };
   let status = presence.get("client_status");
   let shown = DEVICES.map(|(device, ..)| {
      let status = base::text(status.as_ref()?, device)?;
      Some(COLORS.iter().find(|(name, _)| *name == status)?.1)
   });
   let before = SEEN.with_borrow_mut(|seen| seen.insert(user, shown));
   if before.unwrap_or_default() != shown {
      DECORATORS.with_borrow(|decorators| {
         for decorator in decorators {
            decorator.invalidate(Some(user));
         }
      });
   }
}

struct PlatformIndicators;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway],
   description: "Shows whether people are on a computer, a phone or the web, next to their name.",
   version: "0.2.0",
   author: "kemo, sunnie, Nuckyz, V",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for PlatformIndicators {
   async fn init() -> Result<(), String> {
      let decorators = [Decoration::MemberName, Decoration::AuthorName]
         .into_iter()
         .map(|place| decorate(Hook::Devices.into(), place.name(), 0))
         .collect::<Result<Vec<_>, _>>()?;
      DECORATORS.set(decorators);
      events::on(Hook::Changed, Event::PresenceUpdate.name())?;
      events::on(Hook::Started, Event::ReadySupplemental.name())
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      if matches!(tag, Hook::Changed) {
         return take(&json);
      }
      if let Some(all) = json.get("merged_presences") {
         items(&all, "friends").iter().for_each(take);
         for server in items(&all, "guilds") {
            server.items().iter().for_each(take);
         }
      }
   }

   fn render(_tag: Hook, user: u64) -> Option<Rendered> {
      let shown = SEEN.with_borrow(|seen| seen.get(&user).copied())?;
      let on = DEVICES
         .iter()
         .zip(shown)
         .filter_map(|(device, color)| Some((device, color?)))
         .collect::<Vec<_>>();
      if on.is_empty() {
         return None;
      }
      Some(Rendered {
         pieces: vec![Piece {
            text:  on.iter().map(|((_, name, _), _)| *name).collect::<Vec<_>>().join(", "),
            color: None,
            icons: on
               .iter()
               .map(|((.., path), color)| {
                  Glyph {
                     art:   GlyphArt::Svg(format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill-rule="evenodd" d="{path}"/></svg>"#
                     )),
                     color: Some(*color),
                     uri:   None,
                  }
               })
               .collect(),
         }],
         tint:   None,
      })
   }
}
