// Original authors: vMohammad (840854894881538079)
//
// FontLoader for Pandacord, a port of FontLoader
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/fontLoader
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;

use std::cell::RefCell;

use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   appearance::{
      Look,
      fonts,
      set_fonts,
   },
   types::Place,
   ui::toast,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "main",
      title = "Font for text",
      description = "Its name, like Segoe UI. Leave it empty for Discord's.",
      default = ""
   )]
   main:  String,
   #[setting(
      key = "mono",
      title = "Font for code",
      description = "Its name, like Consolas. Leave it empty for Discord's.",
      default = ""
   )]
   mono:  String,
   #[setting(key = "list", title = "Show the fonts I have")]
   _list: (),
}

thread_local! {
   static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
}

/// The installed name of the font someone typed, empty without one.
fn known(typed: &str, installed: &[String]) -> String {
   let name = typed.trim();
   if name.is_empty() {
      return String::new();
   }
   let found = installed
      .iter()
      .find(|font| font.to_lowercase() == name.to_lowercase());
   if found.is_none() {
      toast(&format!("You have no font named {name}"));
   }
   found.cloned().unwrap_or_default()
}

fn apply(options: &Options) {
   let Ok(installed) = fonts() else {
      return;
   };
   let main = known(&options.main, &installed);
   let mono = known(&options.mono, &installed);
   if main.is_empty() && mono.is_empty() {
      LOOK.set(None);
      return;
   }
   match set_fonts(&main, &mono) {
      Ok(look) => LOOK.set(Some(look)),
      Err(_) => toast("Could not change the fonts"),
   }
}

struct FontLoader;

#[sunbird_sdk::plugin(
   settings: Options, grants: [],
   description: "Replaces Discord's fonts with ones installed on your computer.",
   version: "0.2.0",
   author: "vMohammad",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for FontLoader {
   async fn init() -> Result<(), String> {
      apply(&Options::load());
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      apply(&options);
   }

   async fn setting_pressed(_key: String) {
      let text = fonts()
         .map(|fonts| fonts.join("\n"))
         .ok()
         .filter(|fonts| !fonts.is_empty())
         .unwrap_or_else(|| "This Discord version does not let fonts be changed.".to_owned());
      sheet::show("Installed fonts", &text, false);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}
