use std::cell::{
   Cell,
   RefCell,
};

use exports::sunbird::plugin::{
   discord_write_handler,
   messages_handler,
   ui_handler,
};
use sunbird::plugin::{
   discord::{
      Interceptor,
      Method,
      Request,
      Route,
   },
   discord_write::intercept_requests,
   entities::{
      Body,
      MessageFlags,
   },
   messages::{
      SendHook,
      hook_send,
   },
   log::{
      Level,
      write,
   },
   types::{
      Icon,
      Place,
   },
   ui::{
      Button,
      ButtonStyle,
      Component,
      Mounted,
      Node,
      UiError,
      mount,
   },
};
use sunbird_sdk::{
   Api,
   Slot,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "always",
      title = "Send every message silently",
      description = "Nobody gets a notification or a sound, like @silent",
      default = false
   )]
   always: bool,
   #[setting(
      key = "prefix",
      title = "Silent prefix",
      description = "A message starting with this goes out silently, without the prefix. Empty \
                     turns it off",
      default = "!s "
   )]
   prefix: String,
   #[setting(
      key = "sticky",
      title = "Keep the button on",
      description = "The bell in the message box silences only the next message. This keeps it on \
                     until you press it again",
      default = false
   )]
   sticky: bool,
}

const BELL: &str =
   "M12 2a7 7 0 0 0-7 7v5l-2 3v1h18v-1l-2-3V9a7 7 0 0 0-7-7zm-2.5 18a2.5 2.5 0 0 0 5 0z";
const SLASH: &str = "M3.3 2 2 3.3 20.7 22l1.3-1.3z";

fn look(on: bool) -> Component {
   let slash = if on {
      format!(r#"<path d="{SLASH}"/>"#)
   } else {
      String::new()
   };
   Component::Button(Button {
      label:    format!("Send silently ({})", if on { "on" } else { "off" }),
      icon:     Some(Icon::Svg(format!(
         r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{BELL}"/>{slash}</svg>"#
      ))),
      style:    ButtonStyle::Icon,
      active:   on,
      disabled: false,
   })
}

/// Turns the button on or off.
fn press(on: bool) {
   PRESSED.set(on);
   BUTTON.with_borrow(|button| {
      if let Some((node, _)) = button
         && let Err(err) = node.update(&look(on))
      {
         write(Level::Warn, &format!("silent-message-toggle: {err}"));
      }
   });
}

thread_local! {
   static NEXT_SILENT: Cell<bool> = const { Cell::new(false) };
   static PRESSED: Cell<bool> = const { Cell::new(false) };
   static BUTTON: RefCell<Option<(Node, Mounted)>> = const { RefCell::new(None) };
   static HOOKS: RefCell<Vec<Interceptor>> = const { RefCell::new(Vec::new()) };
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

struct Toggle;

impl Toggle {
   fn new() -> Self {
      Self
   }

   fn strip_prefix(&self, options: &Options, text: &str) -> Option<String> {
      if options.prefix.is_empty() || !text.starts_with(&options.prefix) {
         return None;
      }
      let rest = text[options.prefix.len()..].to_owned();
      if rest.trim().is_empty() {
         return None;
      }
      NEXT_SILENT.with(|cell| cell.set(true));
      Some(rest)
   }

   fn silent(&self, options: &Options) -> bool {
      let next = NEXT_SILENT.with(|cell| cell.replace(false));
      let pressed = PRESSED.get();
      if pressed && !options.sticky {
         press(false);
      }
      options.always || next || pressed
   }
}

struct SilentMessageToggle;

#[sunbird_sdk::plugin(settings: Options, grants: [discord_write, messages], description: "Sends messages without notifying anyone, with a button, always, or when they start with a prefix", version: "1.2.0", author: "Lil Poop")]
impl Plugin for SilentMessageToggle {
   async fn init() -> Result<(), String> {
      let hook = intercept_requests(0, &Route {
         method:   Some(Method::Post),
         endpoint: Api::Messages.into(),
      });
      let send = hook_send(0);
      HOOKS.set(vec![hook]);
      SEND.set(Some(send));
      let node = Node::create(0, &look(false))?;
      match mount(Slot::ComposerActions.name(), &node) {
         Ok(mounted) => BUTTON.set(Some((node, mounted))),
         Err(UiError::NotOnThisPlatform) => {},
         Err(err) => {
            write(
               Level::Warn,
               &format!("silent-message-toggle: no button: {}", err.name()),
            )
         },
      }
      Ok(())
   }

   async fn ui_event(_tag: u32, event: ui_handler::Event, _place: Place) {
      if let ui_handler::Event::Press = event {
         press(!PRESSED.get());
      }
   }

   fn send(_tag: u32, text: String, _place: Place) -> messages_handler::Verdict {
      let toggle = Toggle::new();
      let options = Options::load();
      let Some(rest) = toggle.strip_prefix(&options, &text) else {
         return messages_handler::Verdict::Keep;
      };
      messages_handler::Verdict::Replace(rest)
   }

   fn discord_request(
      _tag: u32,
      _request: Request,
      body: &Body,
   ) -> discord_write_handler::RequestVerdict {
      let toggle = Toggle::new();
      let options = Options::load();
      if !toggle.silent(&options) {
         return discord_write_handler::RequestVerdict::Keep;
      }
      for message in body.messages() {
         let _ = message.set_flags(message.flags() | MessageFlags::SUPPRESS_NOTIFICATIONS);
      }
      discord_write_handler::RequestVerdict::Keep
   }
}
