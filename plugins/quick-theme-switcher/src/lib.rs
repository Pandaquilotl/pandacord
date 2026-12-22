// Original authors: prism (390884143749136386)
//
// QuickThemeSwitcher for Pandacord, a port of QuickThemeSwitcher
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/quickThemeSwitcher.discordDesktop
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
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;

use std::cell::RefCell;

use base::{
   choice,
   keep,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   appearance::{
      Look,
      Theme,
      apply_theme,
      clear_theme,
      current_theme,
      themes,
   },
   commands::{
      CommandOption,
      Invocation,
      Outcome,
      Suggestion,
   },
   types::Place,
   ui::{
      Shortcut,
      add_shortcut,
      choose,
      toast,
   },
};

const PICK: u32 = 0;
const THEME: u32 = 1;

thread_local! {
   static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
}

fn list() -> Vec<Theme> {
   themes().unwrap_or_default()
}

fn wear(theme: &Theme) {
   match apply_theme(&theme.file) {
      Ok(look) => {
         LOOK.set(Some(look));
         toast(&format!("Theme: {}", theme.name));
      },
      Err(_) => toast("Could not switch the theme"),
   }
}

async fn pick() {
   let list = list();
   if list.is_empty() {
      return toast("You have no themes yet. Get some in the Themes tab.");
   }
   let current = current_theme();
   let rows = list.iter().map(|theme| {
      let on = if current.as_deref() == Some(&theme.file) {
         " (on)"
      } else {
         ""
      };
      choice(&format!("{}{on}", theme.name))
   });
   let rows = std::iter::once(choice("No theme")).chain(rows).collect();
   match choose(Some("Switch theme".to_owned()), None, rows).await {
      None => {},
      Some(0) => {
         LOOK.set(None);
         clear_theme();
         toast("Theme turned off");
      },
      Some(at) => {
         if let Some(theme) = list.get(at as usize - 1) {
            wear(theme);
         }
      },
   }
}

struct QuickThemeSwitcher;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Switches between your installed themes with Alt+T or /theme.",
   version: "0.2.0",
   author: "prism",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for QuickThemeSwitcher {
   async fn init() -> Result<(), String> {
      keep(add_shortcut(PICK, &Shortcut {
         key:   "t".to_owned(),
         ctrl:  false,
         shift: false,
         alt:   true,
      })?);
      let name = CommandOption {
         autocomplete: true,
         ..slash::typed(
            "name",
            "Part of its name, or none to pick from a list",
            false,
         )
      };
      slash::add(THEME, "theme", "Switches to another theme", vec![name])
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      if tag == PICK && matches!(event, UiEvent::Press) {
         pick().await;
      }
   }

   async fn option_suggestions(
      _tag: u32,
      _invocation: Invocation,
      _option: String,
      typed: String,
      _place: Place,
   ) -> Vec<Suggestion> {
      let typed = typed.to_lowercase();
      list()
         .into_iter()
         .filter(|theme| theme.name.to_lowercase().contains(&typed))
         .map(|theme| {
            Suggestion {
               label: theme.name.clone(),
               value: theme.name,
            }
         })
         .collect()
   }

   async fn command(_tag: u32, args: String, _place: Place) -> Outcome {
      let wanted = args.trim().to_lowercase();
      if wanted.is_empty() {
         pick().await;
         return Outcome::None;
      }
      let list = list();
      let found = list
         .iter()
         .find(|theme| theme.name.to_lowercase() == wanted)
         .or_else(|| {
            list
               .iter()
               .find(|theme| theme.name.to_lowercase().contains(&wanted))
         });
      match found {
         Some(theme) => {
            wear(theme);
            Outcome::None
         },
         None => Outcome::Reply("You have no theme with that name.".to_owned()),
      }
   }
}
