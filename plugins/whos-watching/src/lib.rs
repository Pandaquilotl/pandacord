// Original authors: fres (843448897737064448), thororen (848339671629299742)
//
// WhosWatching for Pandacord, a port of WhosWatching
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/whosWatching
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

use std::cell::RefCell;

use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   ui::{
      Panel,
      UserPanel,
      add_user_panel,
   },
};

#[derive(Default)]
struct Watch {
   panel: Option<UserPanel>,
   /// The key of the stream shown.
   shown: Option<String>,
}

thread_local! {
   static WATCH: RefCell<Watch> = RefCell::default();
}

const STREAM_DELETE: &str = "STREAM_DELETE";

fn show(panel: Option<&Panel>) {
   WATCH.with_borrow(|watch| {
      if let Some(shown) = &watch.panel {
         shown.update(panel);
      }
   });
}

fn hide() {
   WATCH.with_borrow_mut(|watch| watch.shown = None);
   show(None);
}

fn is_shown(key: &str) -> bool {
   WATCH.with_borrow(|watch| watch.shown.as_deref() == Some(key))
}

struct WhosWatching;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Lists who is watching your stream, above your name at the bottom left.",
   version: "0.2.0",
   author: "fres, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for WhosWatching {
   async fn init() -> Result<(), String> {
      let panel = add_user_panel(None)?;
      WATCH.with_borrow_mut(|watch| watch.panel = Some(panel));
      events::on(0_u32, "STREAM_CREATE")?;
      events::on(0_u32, "STREAM_UPDATE")?;
      events::on(0_u32, STREAM_DELETE)
   }

   async fn account_switched(_user: u64) {
      hide();
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      let Some(key) = base::text(&json, "stream_key") else {
         return;
      };
      if payload.event() == STREAM_DELETE {
         if is_shown(&key) {
            hide();
         }
         return;
      }
      // A key ends with the id of who streams.
      let streamer = key
         .rsplit(':')
         .next()
         .and_then(|user| user.parse::<u64>().ok());
      let (Some(viewers), Some(me)) = (json.get("viewer_ids"), current_user()) else {
         return;
      };
      if streamer != Some(me) {
         return;
      }
      WATCH.with_borrow_mut(|watch| watch.shown = Some(key.clone()));
      let viewers = viewers
         .items()
         .iter()
         .filter_map(|viewer| viewer.unsigned())
         .filter(|&viewer| viewer != me)
         .collect::<Vec<_>>();
      let listed = &viewers[..viewers.len().min(20)];
      let names = stores::names(listed).await;
      if !is_shown(&key) {
         return;
      }
      let people = listed
         .iter()
         .map(|viewer| names.get(viewer).map_or("someone", String::as_str))
         .collect::<Vec<_>>();
      // The panel cuts long lines, so names go three to a line.
      let lines = people
         .chunks(3)
         .map(|line| line.join(", "))
         .collect::<Vec<_>>();
      show(Some(&Panel {
         image:    None,
         title:    match viewers.len() {
            1 => "1 person is watching".to_owned(),
            count => format!("{count} people are watching"),
         },
         subtitle: lines.join(",\n"),
         progress: None,
         buttons:  Vec::new(),
      }));
   }
}
