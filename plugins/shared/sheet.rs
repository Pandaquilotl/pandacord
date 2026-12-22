//! A dialog with a text to read, select and copy.

use std::cell::RefCell;

use crate::{
   exports::sunbird::plugin::ui_handler::Event,
   sunbird::plugin::ui::{
      Align,
      Button,
      ButtonStyle,
      Component,
      Dialog,
      DialogSize,
      Mounted,
      Node,
      Space,
      Stack,
      Text,
      TextStyle,
      copy,
      open_dialog,
      toast,
   },
};

/// Tags no plugin gets near by counting its own from 0.
const ROOT: u32 = u32::MAX;
const COPY: u32 = u32::MAX - 1;
const PLAIN: u32 = u32::MAX - 2;

struct Open {
   _dialog: Mounted,
   text:    String,
}

thread_local! {
   static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn stack() -> Stack {
   Stack {
      gap:   Space::Md,
      align: Align::Stretch,
      wrap:  false,
   }
}

fn build(title: &str, text: &str, copies: bool) -> Result<Mounted, String> {
   let root = Node::create(ROOT, &Component::Column(stack()))?;
   root.insert(
      &Node::create(
         PLAIN,
         &Component::Text(Text {
            value: text.to_owned(),
            style: TextStyle::Code,
            color: None,
         }),
      )?,
      None,
   );
   let footer = if copies {
      let footer = Node::create(PLAIN, &Component::Row(stack()))?;
      footer.insert(
         &Node::create(
            COPY,
            &Component::Button(Button {
               label:    "Copy".to_owned(),
               icon:     None,
               style:    ButtonStyle::Primary,
               active:   false,
               disabled: false,
            }),
         )?,
         None,
      );
      Some(footer)
   } else {
      None
   };
   let dialog = Dialog {
      title:    title.to_owned(),
      subtitle: None,
      size:     DialogSize::Medium,
   };
   Ok(open_dialog(&dialog, &root, footer.as_ref())?)
}

/// Shows `text` under `title`, with a Copy button when `copies`.
pub fn show(title: &str, text: &str, copies: bool) {
   match build(title, text, copies) {
      Ok(dialog) => {
         OPEN.set(Some(Open {
            _dialog: dialog,
            text:    text.to_owned(),
         }));
      },
      Err(err) => crate::base::warn(&format!("could not open {title}: {err}")),
   }
}

/// Takes an event of the dialog's, and says whether it was one.
pub fn event(tag: u32, event: &Event) -> bool {
   match (tag, event) {
      (COPY, Event::Press) => {
         if let Some(open) = OPEN.take() {
            copy(&open.text);
            toast("Copied");
         }
      },
      (ROOT, Event::Dismissed) => OPEN.set(None),
      (ROOT | COPY | PLAIN, _) => {},
      _ => return false,
   }
   true
}
