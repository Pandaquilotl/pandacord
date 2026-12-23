//! Hooks that change what Discord receives, for as long as the plugin runs.

use sunbird_sdk::{
   Api,
   Event,
};

use crate::{
   base::keep,
   sunbird::plugin::{
      discord::{
         Method,
         Route,
      },
      discord_write::intercept_responses,
      gateway::Filter,
      rewrite::intercept,
   },
};

const ANY: Filter = Filter {
   channel: None,
   guild:   None,
   author:  None,
};

/// Asks `rewrite` about each `event` before Discord sees it.
pub fn before(tag: impl Into<u32>, event: Event) -> Result<(), String> {
   keep(intercept(tag.into(), event.name(), ANY)?);
   Ok(())
}

/// Hands `discord_rewrite_response` the messages Discord loads into a channel,
/// which come from its API and not from the gateway.
pub fn history(tag: impl Into<u32>) {
   keep(intercept_responses(tag.into(), &Route {
      method:   Some(Method::Get),
      endpoint: Api::Messages.into(),
   }));
}
