use std::{
   cell::RefCell,
   collections::HashMap,
};

use sunbird::plugin::{
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   host::{
      current_user,
      now,
      sleep,
   },
   ui::{
      Panel,
      UserPanel,
      add_user_panel,
   },
};
use sunbird_sdk::Event;

#[derive(Default)]
struct State {
   hooks:    Vec<Subscription>,
   panel:    Option<UserPanel>,
   /// Your accounts, each with the voice session its READY named. Desktop
   /// keeps all of them connected, so a call lasts through an account switch.
   accounts: HashMap<u64, Option<String>>,
   /// The account in a call and its channel.
   call:     Option<(u64, u64)>,
   /// When the current call started, 0 outside one. A tick loop stops once it
   /// no longer matches.
   started:  u64,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::default();
}

/// `M:SS`, or `H:MM:SS` past an hour.
fn format(ms: u64) -> String {
   let seconds = ms / 1000;
   let minutes = seconds / 60;
   if minutes >= 60 {
      format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds % 60)
   } else {
      format!("{minutes}:{:02}", seconds % 60)
   }
}

fn drawn(since: u64) -> Panel {
   Panel {
      image:    None,
      title:    "In call".to_owned(),
      subtitle: format(now().saturating_sub(since)),
      progress: None,
      buttons:  Vec::new(),
   }
}

/// Moves `user` to `channel`, and returns when the call started if a new one
/// did.
fn follow(
   state: &mut State,
   user: u64,
   channel: Option<u64>,
   session: Option<&str>,
) -> Option<u64> {
   // An account has one voice state, so a call another of its devices took ends
   // this one. No session is known before a READY, when the plugin was turned on
   // with Discord already running.
   let known = state.accounts.get(&user)?.as_deref();
   let elsewhere = known.is_some() && session.is_some() && session != known;
   let call = channel.filter(|_| !elsewhere).map(|channel| (user, channel));
   let ends_another = call.is_none() && state.call.is_none_or(|(caller, _)| caller != user);
   if ends_another || call == state.call {
      return None;
   }
   state.call = call;
   if call.is_none() {
      state.started = 0;
      if let Some(panel) = &state.panel {
         panel.update(None);
      }
      return None;
   }
   state.started = now();
   Some(state.started)
}

struct CallTimer;

#[sunbird_sdk::plugin(
   platform: "desktop",
   grants: [gateway],
   description: "Shows how long you have been in a voice call (Desktop)",
   version: "0.4.0",
   author: "pieter0101",
)]
impl Plugin for CallTimer {
   async fn init() -> Result<(), String> {
      let all = Filter {
         channel: None,
         guild:   None,
         author:  None,
      };
      let panel = add_user_panel(None)?;
      let hooks = vec![
         subscribe(0, Event::Ready.name(), all)?,
         subscribe(0, Event::VoiceStateUpdate.name(), all)?,
      ];

      STATE.with_borrow_mut(|state| {
         state.hooks = hooks;
         state.panel = Some(panel);
         state.accounts.extend(current_user().map(|user| (user, None)));
      });
      Ok(())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      if payload.event() == Event::Ready.name() {
         let me = json
            .get("user")
            .and_then(|user| user.get("id"))
            .and_then(|id| id.unsigned());
         let session = json.get("session_id").and_then(|id| id.text());
         STATE.with_borrow_mut(|state| {
            state.accounts.extend(me.map(|user| (user, session)));
         });
         return;
      }

      let user = json.get("user_id").and_then(|id| id.unsigned());
      let channel = json.get("channel_id").and_then(|id| id.unsigned());
      let session = json.get("session_id").and_then(|id| id.text());
      let Some(since) = STATE.with_borrow_mut(|state| {
         follow(state, user?, channel, session.as_deref())
      }) else {
         return;
      };

      while STATE.with_borrow(|state| {
         let live = state.started == since;
         if live && let Some(panel) = &state.panel {
            panel.update(Some(&drawn(since)));
         }
         live
      }) {
         let wait = 1000 - now().saturating_sub(since) % 1000;
         sleep(u32::try_from(wait).unwrap_or(1000)).await;
      }
   }

   async fn account_switched(user: u64) {
      STATE.with_borrow_mut(|state| {
         state.accounts.entry(user).or_default();
      });
   }
}
