// Original authors: Leon135 (309275452231385088), prism (390884143749136386),
// Kyuuhachi (236588665420251137), SomeAspy (516750892372852754)
//
// Declutter for Pandacord, a port of Declutter
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/declutter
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

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "gift",
      title = "Hide the gift button in the message box",
      default = true,
      hide = "composer.gift"
   )]
   gift:   bool,
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "nitro",
      title = "Hide Nitro in the DM list",
      default = true,
      hide = "dm.nitro"
   )]
   nitro:  bool,
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "shop",
      title = "Hide Shop in the DM list",
      default = true,
      hide = "dm.shop"
   )]
   shop:   bool,
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "quests",
      title = "Hide Quests in the DM list",
      default = true,
      hide = "dm.quests"
   )]
   quests: bool,
}

struct Declutter;

#[sunbird_sdk::plugin(
   settings: Options, grants: [],
   description: "Hides Discord's shop, Nitro, quest and gift buttons.",
   version: "0.2.0",
   author: "Leon135, prism, Kyuuhachi, SomeAspy",
   platform: "desktop",
)]
impl Plugin for Declutter {}
