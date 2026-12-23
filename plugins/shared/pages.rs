//! A tab on profiles, laid out as blocks. On desktop it opens as a page from
//! the menu of a message.

use std::{
   cell::RefCell,
   pin::Pin,
   rc::Rc,
};

use crate::{
   exports::sunbird::plugin::ui_handler::Event,
   sunbird::plugin::ui::{
      Align,
      Button,
      ButtonStyle,
      Component,
      Image,
      Input,
      InputStyle,
      Mounted,
      Node,
      ProfileTab,
      Space,
      Stack,
      Text,
      TextStyle,
      add_profile_tab,
   },
};

/// Where the tags of a page's nodes start, past any a plugin counts from 0.
const FIRST: u32 = 1 << 20;
const PLAIN: u32 = FIRST - 1;

type Work = Pin<Box<dyn Future<Output = ()>>>;
type Handler = Rc<dyn Fn(String) -> Work>;

pub struct Act {
   label:  String,
   danger: bool,
   run:    Handler,
}

/// A button that runs `run`.
pub fn act<F: Future<Output = ()> + 'static>(
   label: impl Into<String>,
   run: impl Fn() -> F + 'static,
) -> Act {
   Act {
      label:  label.into(),
      danger: false,
      run:    Rc::new(move |_| Box::pin(run())),
   }
}

impl Act {
   pub const fn danger(mut self) -> Self {
      self.danger = true;
      self
   }
}

#[derive(Default)]
pub struct Entry {
   pub avatar:   Option<String>,
   pub title:    String,
   pub subtitle: String,
   pub text:     String,
   pub badges:   Vec<String>,
   pub actions:  Vec<Act>,
}

pub enum Block {
   Text {
      title: Option<String>,
      text:  String,
      color: Option<u32>,
   },
   Entry(Entry),
   Input {
      placeholder: String,
      submit:      Handler,
   },
   Buttons(Vec<Act>),
}

pub fn say(text: impl Into<String>) -> Block {
   Block::Text {
      title: None,
      text:  text.into(),
      color: None,
   }
}

pub fn section(title: impl Into<String>, text: impl Into<String>) -> Block {
   Block::Text {
      title: Some(title.into()),
      text:  text.into(),
      color: None,
   }
}

/// A text box with a button under it that hands `submit` its text and empties
/// it.
pub fn input<F: Future<Output = ()> + 'static>(
   placeholder: impl Into<String>,
   submit: impl Fn(String) -> F + 'static,
) -> Block {
   Block::Input {
      placeholder: placeholder.into(),
      submit:      Rc::new(move |text| Box::pin(submit(text))),
   }
}

/// A text box as the page shows it.
struct Field {
   tag:    u32,
   node:   Node,
   /// The tag of the button that hands its text over.
   button: u32,
   typed:  String,
}

#[derive(Default)]
struct Page {
   tab:      Option<ProfileTab>,
   shown:    Option<Mounted>,
   handlers: Vec<Handler>,
   inputs:   Vec<Field>,
}

thread_local! {
   static PAGE: RefCell<Page> = RefCell::default();
}

pub fn add(tag: impl Into<u32>, title: &str) -> Result<(), String> {
   let tab = add_profile_tab(tag.into(), title, 0)?;
   PAGE.with_borrow_mut(|page| page.tab = Some(tab));
   Ok(())
}

const fn stack(gap: Space, align: Align) -> Stack {
   Stack {
      gap,
      align,
      wrap: false,
   }
}

fn words(value: &str, style: TextStyle, color: Option<u32>) -> Result<Node, String> {
   Ok(Node::create(
      PLAIN,
      &Component::Text(Text {
         value: value.to_owned(),
         style,
         color,
      }),
   )?)
}

fn picture(url: &str, size: u32) -> Option<Node> {
   // One the plugin may not load is left out, as the page reads without it.
   Node::create(
      PLAIN,
      &Component::Image(Image {
         url:    url.to_owned(),
         width:  size,
         height: size,
      }),
   )
   .ok()
}

#[derive(Default)]
struct Build {
   handlers: Vec<Handler>,
   inputs:   Vec<Field>,
}

impl Build {
   fn tag(&mut self, handler: Handler) -> u32 {
      self.handlers.push(handler);
      FIRST + u32::try_from(self.handlers.len()).unwrap_or(0) - 1
   }

   fn buttons(&mut self, acts: Vec<Act>) -> Result<Node, String> {
      let row = Node::create(
         PLAIN,
         &Component::Row(Stack {
            wrap: true,
            ..stack(Space::Sm, Align::Center)
         }),
      )?;
      for act in acts {
         let tag = self.tag(act.run);
         let button = Button {
            label:    act.label,
            icon:     None,
            style:    if act.danger {
               ButtonStyle::Danger
            } else {
               ButtonStyle::Secondary
            },
            active:   false,
            disabled: false,
         };
         row.insert(&Node::create(tag, &Component::Button(button))?, None);
      }
      Ok(row)
   }

   fn entry(&mut self, entry: Entry) -> Result<Node, String> {
      let row = Node::create(PLAIN, &Component::Row(stack(Space::Md, Align::Start)))?;
      if let Some(avatar) = entry.avatar.and_then(|url| picture(&url, 40)) {
         row.insert(&avatar, None);
      }
      let column = Node::create(PLAIN, &Component::Column(stack(Space::Xs, Align::Start)))?;
      let head = Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center)))?;
      head.insert(&words(&entry.title, TextStyle::Label, None)?, None);
      for badge in entry.badges.iter().filter_map(|url| picture(url, 18)) {
         head.insert(&badge, None);
      }
      if !entry.subtitle.is_empty() {
         head.insert(&words(&entry.subtitle, TextStyle::Muted, None)?, None);
      }
      column.insert(&head, None);
      if !entry.text.is_empty() {
         column.insert(&words(&entry.text, TextStyle::Body, None)?, None);
      }
      if !entry.actions.is_empty() {
         column.insert(&self.buttons(entry.actions)?, None);
      }
      row.insert(&column, None);
      Ok(row)
   }

   fn root(&mut self, blocks: Vec<Block>) -> Result<Node, String> {
      let root = Node::create(PLAIN, &Component::Column(stack(Space::Lg, Align::Stretch)))?;
      for block in blocks {
         match block {
            Block::Text { title, text, color } => {
               if let Some(title) = title {
                  root.insert(&words(&title, TextStyle::Heading, None)?, None);
               }
               if !text.is_empty() {
                  root.insert(&words(&text, TextStyle::Body, color)?, None);
               }
            },
            Block::Entry(entry) => root.insert(&self.entry(entry)?, None),
            Block::Input {
               placeholder,
               submit,
            } => {
               let button = self.tag(submit.clone());
               let tag = self.tag(submit);
               let node = Node::create(
                  tag,
                  &Component::Input(Input {
                     initial: String::new(),
                     placeholder,
                     style: InputStyle::Plain,
                     multiline: false,
                  }),
               )?;
               root.insert(&node, None);
               root.insert(
                  &Node::create(
                     button,
                     &Component::Button(Button {
                        label:    "Save".to_owned(),
                        icon:     None,
                        style:    ButtonStyle::Primary,
                        active:   false,
                        disabled: false,
                     }),
                  )?,
                  None,
               );
               self.inputs.push(Field {
                  tag,
                  node,
                  button,
                  typed: String::new(),
               });
            },
            Block::Buttons(acts) => root.insert(&self.buttons(acts)?, None),
         }
      }
      Ok(root)
   }
}

/// Puts `blocks` on the tab of `user`'s profile, in place of what it showed.
pub fn show(user: u64, blocks: Vec<Block>) {
   let mut build = Build::default();
   let shown = build.root(blocks).and_then(|root| {
      PAGE.with_borrow_mut(|page| {
         let tab = page.tab.as_ref().ok_or("no tab")?;
         page.shown = Some(tab.show(user, &root)?);
         page.handlers = build.handlers;
         page.inputs = build.inputs;
         Ok(())
      })
   });
   if let Err(err) = shown {
      crate::base::warn(&format!("could not show the page: {err}"));
   }
}

/// Runs the handler of a press or a submitted text on the page.
pub async fn event(tag: u32, event: &Event) {
   let ready = PAGE.with_borrow_mut(|page| {
      let field = page
         .inputs
         .iter_mut()
         .find(|field| [field.tag, field.button].contains(&tag));
      let typed = match (event, field) {
         (Event::Input(text), Some(field)) => {
            text.clone_into(&mut field.typed);
            return None;
         },
         (Event::Submit(text), Some(field)) => {
            field.typed.clear();
            field.node.set_input("");
            text.clone()
         },
         (Event::Press, Some(field)) => {
            field.node.set_input("");
            std::mem::take(&mut field.typed)
         },
         (Event::Press, None) => String::new(),
         _ => return None,
      };
      let handler = page.handlers.get(tag.checked_sub(FIRST)? as usize)?;
      Some((handler.clone(), typed))
   });
   if let Some((handler, typed)) = ready {
      handler(typed).await;
   }
}
