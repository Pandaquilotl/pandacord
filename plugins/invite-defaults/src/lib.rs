// Original authors: VillainsRule
//
// InviteDefaults for Pandacord, a port of InviteDefaults
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/inviteDefaults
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

use base::keep;
use exports::sunbird::plugin::discord_write_handler::RequestVerdict;
use sunbird::plugin::{
   discord::{
      Endpoint,
      Method,
      Pattern,
      Request,
      Route,
   },
   discord_write::intercept_requests,
   entities::Body,
};

#[derive(Clone, Copy, sunbird_sdk::Choice)]
enum Age {
   #[choice(value = "0", label = "Forever")]
   Forever,
   #[choice(value = "1800", label = "30 minutes")]
   HalfHour,
   #[choice(value = "3600", label = "1 hour")]
   Hour,
   #[choice(value = "21600", label = "6 hours")]
   SixHours,
   #[choice(value = "43200", label = "12 hours")]
   HalfDay,
   #[choice(value = "86400", label = "1 day")]
   Day,
   #[choice(value = "604800", label = "7 days")]
   Week,
}

#[derive(Clone, Copy, sunbird_sdk::Choice)]
enum Uses {
   #[choice(value = "0", label = "Any number of people")]
   Any,
   #[choice(value = "1", label = "1 person")]
   One,
   #[choice(value = "5", label = "5 people")]
   Five,
   #[choice(value = "10", label = "10 people")]
   Ten,
   #[choice(value = "25", label = "25 people")]
   TwentyFive,
   #[choice(value = "50", label = "50 people")]
   Fifty,
   #[choice(value = "100", label = "100 people")]
   Hundred,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "age", title = "Invites last", default = Age::Forever)]
   age:       Age,
   #[setting(key = "uses", title = "Invites work for", default = Uses::Any)]
   uses:      Uses,
   #[setting(
      key = "temporary",
      title = "Remove people who get no role once they go offline",
      default = false
   )]
   temporary: bool,
}

/// Seconds Discord's own invites last unless you choose otherwise.
const USUAL_AGE: u64 = 604_800;

struct InviteDefaults;

#[sunbird_sdk::plugin(
   settings: Options, grants: [discord_write],
   description: "Picks how long new server invites last and how often they can be used.",
   version: "0.2.0",
   author: "VillainsRule",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for InviteDefaults {
   async fn init() -> Result<(), String> {
      keep(intercept_requests(0, &Route {
         method:   Some(Method::Post),
         endpoint: Endpoint::Path(Pattern {
            prefix: "/channels/".to_owned(),
            suffix: Some("/invites".to_owned()),
         }),
      }));
      Ok(())
   }

   fn discord_request(_tag: u32, _request: Request, body: &Body) -> RequestVerdict {
      let Some(invite) = body.json() else {
         return RequestVerdict::Keep;
      };
      let number = |key| base::id(&invite, key);
      // Anything but the usual values was picked in the invite window, and an
      // invite to a stream or an activity is made for the moment.
      if number("target_type").unwrap_or(0) == 0
         && number("max_age").unwrap_or(USUAL_AGE) == USUAL_AGE
         && number("max_uses").unwrap_or(0) == 0
      {
         let options = Options::load();
         invite.set("max_age", options.age.as_str());
         invite.set("max_uses", options.uses.as_str());
         invite.set("temporary", &options.temporary.to_json());
      }
      RequestVerdict::Keep
   }
}
