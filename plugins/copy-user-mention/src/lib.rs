// Original authors: Cortex (913205935319691335), castdrian (224617799434108928)
//
// CopyUserMention for Pandacord, a port of CopyUserMention
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/copyUserMention
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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

struct CopyUserMention;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Adds Copy Mention to people's menus. Paste it in a message to mention them.",
   version: "0.2.0",
   author: "Cortex, castdrian",
   platform: "desktop",
)]
impl Plugin for CopyUserMention {
   async fn init() -> Result<(), String> {
      menu_row(0_u32, MenuTarget::User, "Copy Mention", false)
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, user: u64) {
      copy(&format!("<@{user}>"));
      toast("Copied");
   }
}
