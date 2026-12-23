// Original authors: Cynosphere (150745989836308480), Nuckyz
// (235834946571337729)
//
// SpotifyCrack for Pandacord, a port of SpotifyCrack
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/spotifyCrack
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

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "voice",
      title = "Do not pause Spotify while I talk",
      default = true,
      tweak = SpotifyKeepPlayingInVoice
   )]
   voice: bool,
   #[expect(dead_code, reason = "the host reads this switch itself")]
   #[setting(
      key = "idle",
      title = "Keep showing what I listen to while I am idle",
      default = true,
      tweak = SpotifyKeepActivityWhenIdle
   )]
   idle:  bool,
}

struct SpotifyCrack;

#[sunbird_sdk::plugin(
   settings: Options, grants: [],
   description: "Keeps Spotify playing while you talk in voice, and keeps showing it while you are idle.",
   version: "0.2.0",
   author: "Cynosphere, Nuckyz",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for SpotifyCrack {}
