//! Decorations whose answer takes a look into the cache or a request, which
//! `render` can't wait for: it asks for a `deferred` call the first time an
//! item shows, and draws what that found.

use std::{
   cell::RefCell,
   collections::HashMap,
};

use sunbird_sdk::Decoration;

use crate::sunbird::plugin::{
   host::defer,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};

/// Answers kept before all are asked for again as they show.
const KEPT: usize = 4096;

struct Notes {
   decorator: Decorator,
   known:     HashMap<u64, Option<Rendered>>,
}

thread_local! {
   static NOTES: RefCell<HashMap<u32, Notes>> = RefCell::new(HashMap::new());
}

pub fn add(tag: impl Into<u32>, place: Decoration, priority: i32) -> Result<(), String> {
   let tag = tag.into();
   let decorator = decorate(tag, place.name(), priority)?;
   NOTES.with_borrow_mut(|notes| {
      notes.insert(tag, Notes {
         decorator,
         known: HashMap::new(),
      })
   });
   Ok(())
}

/// What is known for `id`, asking for it with `defer(tag, id)` the first time.
pub fn render(tag: impl Into<u32>, id: u64) -> Option<Rendered> {
   let tag = tag.into();
   NOTES.with_borrow_mut(|notes| {
      let notes = notes.get_mut(&tag)?;
      if let Some(known) = notes.known.get(&id) {
         return known.clone();
      }
      if notes.known.len() >= KEPT {
         notes.known.clear();
      }
      notes.known.insert(id, None);
      defer(tag, id);
      None
   })
}

pub fn set(tag: impl Into<u32>, id: u64, shown: Option<Rendered>) {
   NOTES.with_borrow_mut(|notes| {
      if let Some(notes) = notes.get_mut(&tag.into()) {
         let blank = shown.is_none();
         if !matches!(notes.known.insert(id, shown), Some(None)) || !blank {
            notes.decorator.invalidate(Some(id));
         }
      }
   });
}

/// Asks anew for `id` when it shows, or for everything without one.
pub fn refresh(tag: impl Into<u32>, id: Option<u64>) {
   NOTES.with_borrow_mut(|notes| {
      if let Some(notes) = notes.get_mut(&tag.into()) {
         match id {
            Some(id) => {
               notes.known.remove(&id);
            },
            None => notes.known.clear(),
         }
         notes.decorator.invalidate(id);
      }
   });
}

pub fn line(text: impl Into<String>) -> Rendered {
   colored(text, None)
}

pub fn colored(text: impl Into<String>, color: Option<u32>) -> Rendered {
   Rendered {
      pieces: vec![Piece {
         text: text.into(),
         color,
         icons: Vec::new(),
      }],
      tint:   None,
   }
}
