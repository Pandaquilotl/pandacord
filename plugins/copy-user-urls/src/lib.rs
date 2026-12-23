// Original authors: castdrian (224617799434108928)
//
// CopyUserURLs for Pandacord, a port of CopyUserURLs
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyUserURLs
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

use base::menu_row;
use sunbird::plugin::ui::{
   MenuTarget,
   copy,
   toast,
};

struct CopyUserUrls;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Adds Copy User URL to people's menus.",
   version: "0.2.0",
   author: "castdrian",
   platform: "desktop",
)]
impl Plugin for CopyUserUrls {
   async fn init() -> Result<(), String> {
      menu_row(0_u32, MenuTarget::User, "Copy User URL", false)
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, user: u64) {
      copy(&format!("https://discord.com/users/{user}"));
      toast("Copied");
   }
}
