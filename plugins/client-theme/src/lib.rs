// Original authors: Nuckyz (235834946571337729)
//
// ClientTheme for Pandacord, a port of ClientTheme
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/clientTheme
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

use std::cell::RefCell;

use sunbird::plugin::{
   appearance::{
      Look,
      theme_css,
   },
   ui::toast,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "color",
      title = "Color",
      description = "Six digits, like #313338",
      default = "#313338"
   )]
   color: String,
}

thread_local! {
   static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
}

/// `color` with each part moved toward black or white by `by` hundredths.
fn shade(color: [u8; 3], by: i32) -> String {
   let [red, green, blue] = color.map(|part| {
      let part = i32::from(part);
      let room = if by < 0 { part } else { 255 - part };
      part + (room * by + 50 * by.signum()) / 100
   });
   format!("#{red:02x}{green:02x}{blue:02x}")
}

fn parse(color: &str) -> Option<[u8; 3]> {
   let color = color.trim();
   let digits = color.strip_prefix('#').unwrap_or(color);
   if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
      return None;
   }
   let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
   Some([red, green, blue])
}

fn apply(options: &Options) {
   let Some(color) = parse(&options.color) else {
      return toast("Write the color as six digits, like #313338");
   };
   let [red, green, blue] = color.map(u32::from);
   let light = red * 299 + green * 587 + blue * 114 > 140_000;
   let css = format!(
      ":root {{
         --bg-primary: {};
         --bg-secondary: {};
         --bg-tertiary: {};
         --bg-elevated: {};
         --ui-border-color: {};
         --text-normal: {};
         --text-muted: {};
      }}",
      shade(color, 0),
      shade(color, -12),
      shade(color, -25),
      shade(color, if light { 30 } else { 7 }),
      shade(color, if light { -30 } else { 15 }),
      if light { "#1e1f22" } else { "#f2f3f5" },
      shade(color, if light { -60 } else { 55 }),
   );
   match theme_css(&css) {
      Ok(look) => LOOK.set(Some(look)),
      Err(_) => toast("This Discord version cannot be themed"),
   }
}

struct ClientTheme;

#[sunbird_sdk::plugin(
   settings: Options, grants: [],
   description: "Colors all of Discord in shades of one color you pick.",
   version: "0.2.0",
   author: "Nuckyz",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ClientTheme {
   async fn init() -> Result<(), String> {
      apply(&Options::load());
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      apply(&options);
   }
}
