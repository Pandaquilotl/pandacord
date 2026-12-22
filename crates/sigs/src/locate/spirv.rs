//! Struct layouts from the SPIR-V modules in a Linux build.
//!
//! Linux builds from 2.0.101989 precompile GPUI's shaders instead of carrying
//! their WGSL source. The modules keep each member's `Offset` decoration but no
//! names, so a struct is told apart by its member offsets alone.

use std::collections::BTreeMap;

use phoenix_hook::image::Image;

const MAGIC: [u8; 4] = 0x0723_0203u32.to_le_bytes();
const HEADER_WORDS: usize = 5;

const MEMBER_DECORATE: u32 = 72;
const OFFSET: u32 = 35;
/// `OpTypeVoid`, the lowest of the type instructions, which all come after the
/// decorations.
const FIRST_TYPE: u32 = 19;
const LAST_TYPE: u32 = 39;

/// Whether some SPIR-V module in `image` has a struct whose members sit at
/// exactly `offsets`, in order.
pub fn reflects(image: &Image<'_>, offsets: &[u32]) -> bool {
   image.find_data(&MAGIC).into_iter().any(|module| {
      structs(image, module)
         .values()
         .any(|members| members.values().eq(offsets))
   })
}

/// Every struct's member offsets by type id and member index.
fn structs(image: &Image<'_>, module: usize) -> BTreeMap<u32, BTreeMap<u32, u32>> {
   let word = |at: usize| {
      let bytes = image.read(module + 4 * at, 4)?;
      Some(u32::from_le_bytes(bytes.try_into().ok()?))
   };
   let mut found = BTreeMap::<u32, BTreeMap<u32, u32>>::new();
   let mut at = HEADER_WORDS;
   while let Some(head) = word(at) {
      let (opcode, words) = (head & 0xFFFF, (head >> 16) as usize);
      // No instruction is zero words long, so this isn't a module.
      if words == 0 || (FIRST_TYPE..=LAST_TYPE).contains(&opcode) {
         break;
      }
      if opcode == MEMBER_DECORATE
         && let (Some(id), Some(member), Some(OFFSET), Some(offset)) = (word(at + 1), word(at + 2), word(at + 3), word(at + 4))
      {
         found.entry(id).or_default().insert(member, offset);
      }
      at += words;
   }
   found
}

#[cfg(test)]
mod tests {
   use phoenix_hook::image::Format;

   use super::{
      FIRST_TYPE,
      HEADER_WORDS,
      MAGIC,
      MEMBER_DECORATE,
      OFFSET,
      reflects,
   };
   use crate::index::test_image::image;

   #[test]
   fn a_struct_is_told_by_all_of_its_member_offsets() {
      let decorate = |id, member, offset| [5 << 16 | MEMBER_DECORATE, id, member, OFFSET, offset];
      let mut words = vec![u32::from_le_bytes(MAGIC)];
      words.resize(HEADER_WORDS, 0);
      // Two structs interleaved, one with its members out of order.
      for instruction in [
         decorate(7, 1, 16),
         decorate(9, 0, 0),
         decorate(7, 0, 0),
         decorate(9, 1, 8),
         decorate(7, 2, 32),
      ] {
         words.extend(instruction);
      }
      words.extend([2 << 16 | FIRST_TYPE, 1]);
      // Past the first type, so not a decoration.
      words.extend(decorate(9, 2, 24));
      let image = image(
         Format::Elf,
         words.iter().flat_map(|word| word.to_le_bytes()).collect(),
      );
      assert!(reflects(&image, &[0, 16, 32]));
      assert!(reflects(&image, &[0, 8]));
      assert!(!reflects(&image, &[0, 16]));
      assert!(!reflects(&image, &[0, 8, 24]));
   }
}
