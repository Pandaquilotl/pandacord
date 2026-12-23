//! The newest items seen, by id.

use std::collections::{
   HashMap,
   VecDeque,
};

pub struct Recent<T> {
   most:  usize,
   known: HashMap<u64, T>,
   order: VecDeque<u64>,
}

impl<T> Recent<T> {
   /// Keeps `most` items and drops the oldest beyond that.
   pub fn new(most: usize) -> Self {
      Self {
         most,
         known: HashMap::new(),
         order: VecDeque::new(),
      }
   }

   pub fn insert(&mut self, id: u64, item: T) {
      if self.known.insert(id, item).is_none() {
         self.order.push_back(id);
      }
      if self.order.len() > self.most
         && let Some(oldest) = self.order.pop_front()
      {
         self.known.remove(&oldest);
      }
   }

   pub fn get(&self, id: u64) -> Option<&T> {
      self.known.get(&id)
   }

   pub fn get_mut(&mut self, id: u64) -> Option<&mut T> {
      self.known.get_mut(&id)
   }
}
