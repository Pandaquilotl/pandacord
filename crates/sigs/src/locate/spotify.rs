//! Spotify behaviors `phoenix.spotify` turns off, each a one-instruction
//! rewrite of `libdiscord/crates/ops-spotify` and the presence builder.

use crate::{
   Found,
   index::{
      Func,
      Index,
      Isa,
      Op,
      Reg,
      Step,
      flow,
   },
   locate::CodePatch,
};

const NO_THUMB: &str = "Desktop Phoenix has no Thumb-2 build";

/// The entry of the function that pauses Spotify after 30 s of talking in
/// voice, which logs `spotify: playback auto paused`, made to return at once.
///
/// Every caller is its timer's poll, which passes the address of its own
/// `Arc` and reaches that slot again after the call to drop it, so the callee
/// only borrows and returning early leaves nothing behind. The check requires
/// that shape at every call site.
pub fn auto_pause(ix: &Index<'_>) -> Found<CodePatch> {
   const ARM64_RET: [u8; 4] = 0xD65F_03C0_u32.to_le_bytes();
   // Room for a `nop` after a call that may unwind, and for an inlined drop's
   // first load.
   const REACH: usize = 3;

   let func = ix
      .literal(b"spotify: playback auto paused")
      .one("spotify auto pause")?;
   let this = ix.isa.arg(0).ok_or("no first argument register")?;
   let sites = ix.call_sites(func.start);
   if sites.is_empty() {
      return Err(format!("spotify auto pause at {func:?} has no callers"));
   }
   for site in sites {
      let caller = ix
         .function(site)
         .ok_or_else(|| format!("spotify auto pause call {site:#x} is outside a function"))?;
      let steps = caller.steps();
      let at = steps
         .iter()
         .position(|step| step.at == site)
         .ok_or_else(|| format!("spotify auto pause call {site:#x} does not decode"))?;
      let (reg, base, offset) = match at.checked_sub(1).map(|lend| steps[lend].op) {
         Some(Op::Offset { reg, base, offset }) => (reg, base, offset),
         Some(Op::Move { dst, src }) if src == ix.isa.sp() => (dst, src, 0),
         _ => return Err(format!("spotify auto pause call {site:#x} passes no local's address")),
      };
      let kept = steps[at + 1..]
         .iter()
         .take(REACH)
         .any(|step| takes_slot(step.op, base, offset) || outlined_takes(ix, step.op, base, offset));
      if reg != this || !kept {
         return Err(format!("spotify auto pause call {site:#x} gives its argument away"));
      }
   }
   match ix.isa {
      #[cfg(desktop_locators)]
      Isa::X86_64 { .. } => CodePatch::at(ix, func.start, &[0xC3]),
      Isa::Aarch64 => CodePatch::at(ix, func.start, &ARM64_RET),
      Isa::Thumb2 => Err(NO_THUMB.into()),
   }
}

const fn takes_slot(op: Op, base: Reg, offset: isize) -> bool {
   match op {
      Op::Offset { base: b, offset: o, .. } | Op::Load { base: b, offset: o, .. } => {
         b == base && o == offset
      },
      Op::Move { src, .. } => src == base && offset == 0,
      _ => false,
   }
}

/// Whether `op` calls an arm64 outlined stub (a few frameless instructions
/// ending in `b` or `ret`) that takes the slot, as both callers' drops do.
fn outlined_takes(ix: &Index<'_>, op: Op, base: Reg, offset: isize) -> bool {
   const MOST: usize = 6;
   let Op::Call(target) = op else {
      return false;
   };
   // Through a linker veneer too, on ELF builds.
   if ix
      .outlined(target, MOST)
      .is_some_and(|stub| stub.iter().any(|step| takes_slot(step.op, base, offset)))
   {
      return true;
   }
   ix.isa == Isa::Aarch64
      && ix.func(target).is_ok_and(|stub| {
         stub
            .steps()
            .iter()
            .take(MOST)
            .take_while(|step| !matches!(step.op, Op::Jump(_) | Op::Ret | Op::Call(_)))
            .any(|step| takes_slot(step.op, base, offset))
      })
}

/// The idle test that hides the Spotify activity while you are idle.
///
/// The presence builder returns its activity through a hidden slot and takes
/// the user's state first (`idle: bool` at +0, `idle_since: u64` at +8) and
/// whether Spotify is shown fifth. It keeps Spotify activities only when
/// `idle_since == 0 && shown`:
///
/// - x86-64 computes `test since, since; sete r8; and r8, shown`, with `shown`
///   in `r9b` on System V or the second stack argument on Win64. Turning the
///   `test` (`85`) into `cmp` (`39`) on the same register sets ZF.
/// - arm64 computes `cmp since, #0; csel wD, wzr, w4, ne; strb wD, [sp, #n]`.
///   `mov wD, w4` in place of the `csel` sets no flags either.
///
/// Either way the flag becomes `shown` alone and presence keeps its `since`.
pub fn idle_activity(ix: &Index<'_>) -> Found<CodePatch> {
   let state = ix.isa.slot_arg(0).ok_or("no state argument register")?;
   let shown = ix.isa.slot_arg(4);
   let mut sites = Vec::new();
   for start in presence_builders(ix) {
      let Ok(func) = ix.func(start) else {
         continue;
      };
      let steps = func.steps();
      for at in after_idle_state(ix, &steps, state)..steps.len() {
         let patch = match ix.isa {
            #[cfg(desktop_locators)]
            Isa::X86_64 { .. } => x86::idle_patch(ix, &steps, at, shown),
            Isa::Aarch64 => {
               arm64::idle_patch(ix, &steps[at..], shown.ok_or("no fifth argument register")?)
            },
            Isa::Thumb2 => return Err(NO_THUMB.into()),
         };
         sites.extend(patch);
      }
   }
   let (at, word) = crate::one("spotify idle flag", &sites)?;
   let length = match ix.isa {
      #[cfg(desktop_locators)]
      Isa::X86_64 { .. } => 1,
      Isa::Aarch64 => 4,
      Isa::Thumb2 => return Err(NO_THUMB.into()),
   };
   CodePatch::at(ix, at, &word.to_le_bytes()[..length])
}

fn presence_builders(ix: &Index<'_>) -> Vec<usize> {
   let presence = ix.source("ops/presence.rs");
   let mut parents = presence.iter().flat_map(Func::calls).collect::<Vec<_>>();
   parents.sort_unstable();
   parents.dedup();

   // On x86 the presence ops reach the builder's caller through short argument
   // shuffles.
   #[cfg(desktop_locators)]
   if matches!(ix.isa, Isa::X86_64 { .. }) {
      parents = parents
         .into_iter()
         .filter_map(|start| ix.func(start).ok())
         .filter(|func| func.end - func.start <= 64)
         .flat_map(|func| func.calls())
         .collect();
   }

   let mut builders = parents
      .into_iter()
      .filter_map(|start| ix.func(start).ok())
      .flat_map(|func| func.calls())
      .collect::<Vec<_>>();
   builders.sort_unstable();
   builders.dedup();
   builders
}

/// The steps of a builder past its reads of the state's `idle` tag (a byte on
/// x86-64, a word on arm64) and `idle_since`, from the argument or a copy.
fn after_idle_state(ix: &Index<'_>, steps: &[Step], state: Reg) -> usize {
   const IDLE: isize = 0;
   const SINCE: isize = 8;
   let (mut idle, mut since) = (None, None);
   let mut at = 0;
   flow::follow(ix.isa, steps, state, |step, holds| {
      match step.op {
         Op::CmpMem { base, offset: IDLE, size: 1 | 4, value: 0 }
         | Op::Load { base, offset: IDLE, size: 1 | 4, .. }
            if holds(base) =>
         {
            idle.get_or_insert(at);
         },
         Op::Load { base, offset: SINCE, size: 8, .. } if holds(base) => {
            since.get_or_insert(at);
         },
         _ => {},
      }
      at += 1;
   });
   match (idle, since) {
      (Some(idle), Some(since)) => idle.max(since) + 1,
      _ => steps.len(),
   }
}

mod arm64 {
   use phoenix_hook::arm64::Insn;

   use crate::index::{
      Index,
      Native,
      Op,
      Reg,
      Step,
      Value,
      op::Cond,
   };

   pub(super) fn idle_patch(ix: &Index<'_>, steps: &[Step], shown: Reg) -> Option<(usize, u32)> {
      const ZR: Reg = 31;
      let (cmp, rest) = steps.split_first()?;
      if !matches!(cmp.native, Native::Arm64(Insn::CmpImm { rn, imm: 0, wide: true }) if rn != ZR) {
         return None;
      }
      // ELF builds schedule other instructions between the three.
      let scheduled = ix.image.function_starts.is_none();
      let gap = scheduled
         && matches!(
            rest.first()?.op,
            Op::Load { .. }
               | Op::Store { .. }
               | Op::LoadPair { .. }
               | Op::StorePair { .. }
               | Op::VecLoad { .. }
               | Op::VecStore { .. }
               | Op::VecLoadPair { .. }
               | Op::VecStorePair { .. }
               | Op::LoadIndexed { .. }
         );
      let (select, after) = rest[usize::from(gap)..].split_first()?;
      let Op::Select {
         dst: flag,
         cond: Cond::Ne,
         if_true: ZR,
         if_false,
         increment: false,
         size: 4,
      } = select.op
      else {
         return None;
      };

      if if_false != shown {
         return None;
      }
      for step in after.iter().take(if scheduled { 8 } else { 1 }) {
         if let Op::Store {
            value: Value::Reg(value),
            base,
            size: 1,
            ..
         } = step.op
            && base == ix.isa.sp()
            && value == flag
            && (scheduled || matches!(step.native, Native::Arm64(Insn::Store { .. })))
         {
            let mov = 0x2A00_03E0 | u32::from(shown) << 16 | u32::from(flag);
            return Some((select.at, mov));
         }
         if matches!(step.op, Op::Call(_) | Op::Jump(_) | Op::Branch(_) | Op::Ret)
            || step.writes & (1 << flag) != 0
         {
            break;
         }
      }
      None
   }
}

#[cfg(desktop_locators)]
mod x86 {
   use crate::{
      index::{
         Index,
         Op,
         Reg,
         Step,
         Value,
         flow::{
            self,
            Val,
         },
         op::{
            Cond,
            LogicOp,
         },
      },
      locate::stack_arg,
   };

   // Past the hidden slot and the four arguments in front of it.
   const WIN64_SHOWN: usize = 5;

   pub(super) fn idle_patch(
      ix: &Index<'_>,
      steps: &[Step],
      at: usize,
      shown: Option<Reg>,
   ) -> Option<(usize, u32)> {
      let [test, set, and, ..] = &steps[at..] else {
         return None;
      };

      let Op::Test {
         lhs,
         rhs: Value::Reg(rhs),
         size: 8,
      } = test.op
      else {
         return None;
      };

      let Op::SetCond {
         dst: flag,
         cond: Cond::Eq,
         size: 1,
      } = set.op
      else {
         return None;
      };

      if lhs != rhs || test.len != 3 || set.len != 3 {
         return None;
      }

      let valid = match and.op {
         Op::LogicMem {
            op: LogicOp::And,
            dst,
            base,
            offset,
            size: 1,
         } => dst == flag && reads_shown(ix, &steps[..=at], base, offset),
         Op::Logic {
            op: LogicOp::And,
            dst,
            lhs: input,
            src: Value::Reg(src),
            size: 1,
         } => dst == flag && input == flag && Some(src) == shown,
         _ => return None,
      };
      valid.then_some((test.at + 1, 0x39))
   }

   /// Whether `[base + offset]` is the caller's `shown` at the last of `steps`,
   /// through `rsp` or a frame pointer set from it.
   fn reads_shown(ix: &Index<'_>, steps: &[Step], base: Reg, offset: isize) -> bool {
      let mut frame = Val::Unknown;
      flow::walk(ix.isa, steps, |_, _, regs| frame = regs[usize::from(base)]);
      matches!(frame, Val::Stack(slot) if stack_arg(ix, slot + offset) == Some(WIN64_SHOWN))
   }
}
