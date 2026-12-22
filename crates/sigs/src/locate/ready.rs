//! `READY`, which Phoenix's session parses itself, past the gateway registry.

use crate::{
   Found,
   index::{
      Func,
      Index,
      Op,
      Reg,
      Value,
   },
};

/// How many instructions open a parse before it has stored its text.
const HEAD: usize = 48;

/// `serde_json::from_slice::<ReadySupplemental>`, `fn(out, ptr, len) -> out`.
///
/// It is the `READY_SUPPLEMENTAL` handler's first call, which stores the text
/// it takes into its reader as it opens. Phoenix's session calls it on the
/// gateway frame too and never passes the event through the registry.
pub fn supplemental_text(ix: &Index<'_>, handler: usize) -> Found<usize> {
   let ptr = ix.isa.slot_arg(0).ok_or("no text argument register")?;
   let len = ix.isa.slot_arg(1).ok_or("no length argument register")?;
   let first = *ix
      .func(handler)?
      .calls()
      .first()
      .ok_or_else(|| format!("READY_SUPPLEMENTAL handler at {handler:#x} makes no call"))?;
   if !stores_text(&ix.func(first)?, ptr, len) {
      return Err(format!(
         "READY_SUPPLEMENTAL handler's first call at {first:#x} takes no text"
      ));
   }
   Ok(first)
}

/// The session's READY handler and the gateway frame's text accessor it reads
/// READY's text through.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct ReadySource {
   /// The handler, a future's poll `fn(out, self, cx) -> out` that parses the
   /// text.
   pub handler: usize,
   /// `fn(&Arc<Frame>) -> &str`. Discord reads READY's text through it again
   /// after the parse to hydrate guilds from the spans the parse recorded.
   pub text:    usize,
}

/// The one function that enters the `ready.parse_step` span and compares the
/// length a call returned with 2 MB.
///
/// Up to that length it parses the text in one step. That call reads the frame's text, and the handler repeats it for the
/// text it parses.
pub fn ready_source(ix: &Index<'_>) -> Found<ReadySource> {
   // A nop can follow the call on Win64.
   const REACH: usize = 3;
   // `<= limit`, or `< limit + 1` on x86-64.
   const LIMIT: std::ops::RangeInclusive<u64> = 0x20_0000..=0x20_0001;

   let mut found = Vec::new();
   for handler in ix.literal(b"ready.parse_step").iter() {
      let steps = handler.steps();
      for (at, step) in steps.iter().enumerate() {
         let Op::Call(text) = step.op else {
            continue;
         };
         let measured = steps[at + 1..]
            .iter()
            .take(REACH)
            .any(|step| matches!(step.op, Op::Cmp { value, .. } if LIMIT.contains(&value)));
         let repeated = steps[at + 1..].iter().any(|step| step.op == Op::Call(text));
         if measured && repeated {
            found.push((handler.start, text));
         }
      }
   }
   let (handler, text) = crate::only(found, "READY text source")?;
   Ok(ReadySource { handler, text })
}

/// Whether `func` stores `ptr` and `len` as it got them to adjacent words.
fn stores_text(func: &Func<'_>, ptr: Reg, len: Reg) -> bool {
   let mut live = 1_u32 << ptr | 1 << len;
   let mut stored = Vec::<(Reg, Reg, isize)>::new();
   for step in func.head(HEAD) {
      let mut store = |value: Reg, base: Reg, offset: isize| {
         if live & 1 << value != 0 {
            stored.push((value, base, offset));
         }
      };
      match step.op {
         Op::Store {
            value: Value::Reg(value),
            base,
            offset,
            size: 8,
         } => store(value, base, offset),
         Op::StorePair {
            values: [first, second],
            base,
            offset,
            size: 8,
         } => {
            store(first, base, offset);
            store(second, base, offset + 8);
         },
         _ => {},
      }
      live &= !step.writes;
   }
   stored
      .iter()
      .any(|&(value, base, offset)| value == ptr && stored.contains(&(len, base, offset + 8)))
}
