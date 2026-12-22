//! The profile popout's role list, which the `expand-profile-roles` tweak
//! draws whole.

use std::collections::{
   BTreeSet,
   HashMap,
};

use iced_x86::Mnemonic;
use phoenix_hook::arm64::Insn;

use crate::{
   Found,
   index::{
      Func,
      Index,
      Isa,
      Native,
      Op,
      Reg,
      Step,
      Value,
      flow,
   },
   locate::{
      CodePatch,
      arm64_b,
      one_decoded,
   },
};

/// The most steps between a value and its use here. The button's branch is 3
/// steps before the second read on Windows, 1 on Linux x86-64 and 4 on macOS,
/// and Linux arm64 moves the offset 4 steps before its read.
const NEAR: usize = 6;

/// The patches that draw every role and leave out the toggle under them.
pub fn expand_roles(ix: &Index<'_>) -> Found<Vec<CodePatch>> {
   let func = ix.literal(b"Collapse Roles").one("profile roles")?;
   inline_toggle(ix, &func).map(Vec::from).or_else(|inline| {
      split_toggle(ix, &func).map_err(|split| format!("{inline}; {split}"))
   })
}

/// Up to 2.0.100825 the builder reads the popout's expanded byte twice. The
/// first read flips it into a collapsed flag, which the first patch holds at
/// the byte itself, 0 while no toggle can set it. The second read sits past a
/// branch that skips the "View All Roles" button when every role fits, which
/// the second patch always takes.
fn inline_toggle(ix: &Index<'_>, func: &Func<'_>) -> Found<[CodePatch; 2]> {
   // macOS 2.0.100825 saves registers and probes the stack through outlined
   // stubs, which a plain call would clobber the first argument across.
   let steps = func.flat_steps();
   let bases = arg_bases(ix, &steps);
   let reads = steps
      .iter()
      .enumerate()
      .filter_map(|(at, step)| {
         byte_read(ix, &steps, at, step, bases[at]).map(|offset| (at, offset))
      })
      .collect::<Vec<_>>();
   let mut twice = reads
      .iter()
      .map(|&(_, offset)| offset)
      .filter(|&offset| reads.iter().filter(|&&(_, other)| other == offset).count() == 2)
      .collect::<Vec<_>>();
   twice.sort_unstable();
   twice.dedup();
   // Windows since 2.0.3 reads other popout bytes twice too, so the
   // expanded byte is the one both patches decode at.
   one_decoded("profile roles expanded byte", twice, |expanded| {
      patches(ix, &steps, &reads, expanded)
   })
}

/// Both patches for the byte at `expanded`, read at the two `reads`.
fn patches(
   ix: &Index<'_>,
   steps: &[Step],
   reads: &[(usize, isize)],
   expanded: isize,
) -> Found<[CodePatch; 2]> {
   let [first, second] = reads
      .iter()
      .filter(|&&(_, offset)| offset == expanded)
      .map(|&(at, _)| at)
      .collect::<Vec<_>>()[..]
   else {
      return Err("profile roles expanded byte is not read twice".into());
   };
   let read_at = steps[second].at;
   let guard = steps[second.saturating_sub(NEAR)..second]
      .iter()
      .rfind(|step| matches!(step.op, Op::Branch(target) if target > read_at))
      .ok_or_else(|| format!("no branch skips the roles button before {read_at:#x}"))?;
   Ok([collapsed_off(ix, steps, first)?, always_skip(ix, guard)?])
}

/// The offset of the byte `step` reads off a non-stack base, `base` past the
/// first argument where that is known, or on arm64 the offset the step before
/// moved into the index register.
fn byte_read(
   ix: &Index<'_>,
   steps: &[Step],
   at: usize,
   step: &Step,
   base: Option<isize>,
) -> Option<isize> {
   match (ix.isa, step.op, step.native) {
      (_, Op::Load { offset, size: 1, .. }, _) if base.is_some_and(|base| base + offset > 0) => {
         base.map(|base| base + offset)
      },
      (_, Op::Load { base, offset, size: 1, .. }, _) if base != ix.isa.sp() && offset > 0 => {
         Some(offset)
      },
      (_, _, Native::Arm64(Insn::LoadReg { rm, size: 1, .. })) => {
         match last_write(steps, at, rm)?.op {
            Op::Imm { value, .. } => isize::try_from(value).ok(),
            _ => None,
         }
      },
      _ => None,
   }
}

/// Patches the `xor r8, 1` after the first read at `read` to `xor r8, 0`, the
/// `mov w, #1` that arm64's `bic` after it takes to `mov w, #0`, or arm64's
/// `eor w, w, #1` to `mov w, w`.
fn collapsed_off(ix: &Index<'_>, steps: &[Step], read: usize) -> Found<CodePatch> {
   let mut after = read + 1..steps.len().min(read + 1 + NEAR);
   let at = if ix.isa == Isa::Aarch64 {
      after.find(|&at| {
         matches!(steps[at].native, Native::Arm64(Insn::Bic { .. }))
            || flips_one(steps[at].native).is_some()
      })
   } else {
      after.next()
   }
   .ok_or_else(|| format!("no flip follows the expanded read at {:#x}", steps[read].at))?;
   let flip = &steps[at];
   match flip.native {
      Native::X86(Mnemonic::Xor) => {
         let last = flip.at + usize::from(flip.len) - 1;
         if ix.image.read(last, 1) != Some(&[1][..]) {
            return Err(format!("the collapsed flip at {:#x} is no xor with 1", flip.at));
         }
         CodePatch::at(ix, last, &[0])
      },
      Native::Arm64(insn) if let Some((rd, rn)) = flips_one(Native::Arm64(insn)) => {
         let orr = 0x2A00_03E0 | u32::from(rn) << 16 | u32::from(rd);
         CodePatch::at(ix, flip.at, &orr.to_le_bytes())
      },
      Native::Arm64(Insn::Bic { rn: one, .. }) => {
         let mov = last_write(steps, at, one)
            .filter(|step| {
               matches!((step.native, step.op), (Native::Arm64(Insn::MovZ { .. }), Op::Imm {
                  value: 1,
                  ..
               }))
            })
            .ok_or_else(|| format!("the bic at {:#x} takes no 1", flip.at))?;
         let word = ix
            .image
            .read(mov.at, 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_le_bytes)
            .ok_or_else(|| format!("{:#x} is unmapped", mov.at))?;
         CodePatch::at(ix, mov.at, &(word & !(0xFFFF << 5)).to_le_bytes())
      },
      _ => Err(format!("the collapsed flip at {:#x} is no xor or bic", flip.at)),
   }
}

/// `(rd, rn)` of an arm64 `eor wd, wn, #1`.
const fn flips_one(native: Native) -> Option<(Reg, Reg)> {
   match native {
      Native::Arm64(Insn::Other(word)) if word & 0xFFFF_FC00 == 0x5200_0000 => {
         Some(((word & 0x1F) as Reg, (word >> 5 & 0x1F) as Reg))
      },
      _ => None,
   }
}

/// What [`arg_bases`] knows before a step: each register as an offset past
/// the builder's first argument or as an immediate, and the frame slots
/// holding such offsets.
#[derive(Clone, Default)]
struct Known {
   offsets: [Option<isize>; 32],
   imms:    [Option<u64>; 32],
   slots:   HashMap<(Reg, isize), isize>,
}

impl Known {
   /// Keeps what `other`, reaching the same step on another path, agrees on.
   fn meet(&mut self, other: &Self) {
      for (mine, theirs) in self.offsets.iter_mut().zip(other.offsets) {
         *mine = mine.filter(|&at| Some(at) == theirs);
      }
      for (mine, theirs) in self.imms.iter_mut().zip(other.imms) {
         *mine = mine.filter(|&value| Some(value) == theirs);
      }
      self.slots.retain(|slot, at| other.slots.get(slot) == Some(at));
   }

   fn forget(&mut self, reg: Reg) {
      self.offsets[usize::from(reg)] = None;
      self.imms[usize::from(reg)] = None;
      self.slots.retain(|&(base, _), _| base != reg);
   }
}

/// Each step's base register as an offset past the builder's first argument,
/// where known. arm64 adds a large offset to it in a register, spills the sum
/// to the frame and reloads it before each read, and steps through it with
/// pre-indexed loads. Code after a return starts from what its branches knew,
/// since an early return restores the frame base.
fn arg_bases(ix: &Index<'_>, steps: &[Step]) -> Vec<Option<isize>> {
   let mut known = Known::default();
   if let Some(arg) = ix.isa.arg(0) {
      known.offsets[usize::from(arg)] = Some(0);
   }
   let mut incoming = HashMap::<usize, Known>::new();
   let mut ended = false;
   let mut bases = Vec::with_capacity(steps.len());
   for (index, step) in steps.iter().enumerate() {
      if let Some(joined) = incoming.remove(&step.at) {
         if ended {
            known = joined;
         } else {
            known.meet(&joined);
         }
      }
      ended = false;
      bases.push(match step.op {
         Op::Load { base, .. } => known.offsets[usize::from(base)],
         _ => None,
      });

      let before = known.clone();
      let offset_of = |reg: Reg| before.offsets[usize::from(reg)];
      for reg in 0..32_u8 {
         let call = matches!(step.op, Op::Call(_)) && !flow::probes_stack(ix.isa, steps, index);
         if step.writes & 1 << reg != 0 || call && ix.isa.caller_saved() & 1 << reg != 0 {
            known.forget(reg);
         }
      }
      match (step.op, step.native) {
         (_, Native::Arm64(Insn::Other(word))) if word & 0xFFE0_FC00 == 0x8B00_0000 => {
            let [rd, rn, rm] = [0, 5, 16].map(|shift| (word >> shift & 0x1F) as Reg);
            let sum = |base: Reg, by: Reg| {
               Some(offset_of(base)? + isize::try_from(before.imms[usize::from(by)]?).ok()?)
            };
            known.offsets[usize::from(rd)] = sum(rn, rm).or_else(|| sum(rm, rn));
         },
         (Op::Imm { reg, value }, _) => known.imms[usize::from(reg)] = Some(value),
         (Op::Move { dst, src }, _) => {
            known.offsets[usize::from(dst)] = offset_of(src);
            known.imms[usize::from(dst)] = before.imms[usize::from(src)];
         },
         (Op::Offset { reg, base, offset }, _) => {
            known.offsets[usize::from(reg)] = offset_of(base).map(|at| at + offset);
         },
         (
            Op::Store {
               value: Value::Reg(value),
               base,
               offset,
               size: 8,
            },
            _,
         ) => {
            match offset_of(value) {
               Some(at) => known.slots.insert((base, offset), at),
               None => known.slots.remove(&(base, offset)),
            };
         },
         (
            Op::Load {
               reg,
               base,
               offset,
               size: 8,
            },
            _,
         ) => known.offsets[usize::from(reg)] = before.slots.get(&(base, offset)).copied(),
         (Op::Branch(target) | Op::Jump(target), _) => {
            incoming
               .entry(target)
               .and_modify(|joined| joined.meet(&before))
               .or_insert_with(|| before.clone());
            ended = matches!(step.op, Op::Jump(_));
         },
         (Op::Ret, _) => ended = true,
         _ => {},
      }
      if let Native::Arm64(Insn::Writeback { rn, imm, .. }) = step.native {
         known.offsets[usize::from(rn)] = offset_of(rn).map(|at| at + imm);
      }
   }
   bases
}

/// The last of the [`NEAR`] steps before `at` that writes `reg`.
fn last_write(steps: &[Step], at: usize, reg: u8) -> Option<&Step> {
   steps[at.saturating_sub(NEAR)..at]
      .iter()
      .rfind(|step| step.writes & 1 << reg != 0)
}

/// Turns the `je` or `b.eq` that skips the button when every role fits into a
/// jump.
fn always_skip(ix: &Index<'_>, guard: &Step) -> Found<CodePatch> {
   let site = guard.at;
   if let Native::Arm64(insn) = guard.native {
      return match insn {
         Insn::BCond { cond: 0, target } => {
            CodePatch::at(ix, site, &arm64_b(site, target)?.to_le_bytes())
         },
         _ => Err(format!("the roles button branch at {site:#x} is no b.eq")),
      };
   }
   // A `je rel32` patch writes two bytes, so they must share an aligned word
   // for a thread to run the old or the new jump whole.
   match ix.image.read(site, 2) {
      Some([0x74, _]) => CodePatch::at(ix, site, &[0xEB]),
      Some([0x0F, 0x84]) if site % 8 != 7 => CodePatch::at(ix, site, &[0x90, 0xE9]),
      _ => Err(format!("the roles button branch at {site:#x} is no patchable je")),
   }
}

/// 2.0.101056 and later build the toggle in its own helper, the function
/// loading "Collapse Roles", two calls below the role section. The section's
/// caller hands the expanded byte to a small helper that flips it into the
/// collapsed flag and selects how many roles show, then selects it as the
/// toggle's state, or 2 for no toggle once every role fits. The patches hold
/// the flag at the byte, select every role, and always select 2.
///
/// 2.0.102128 hands the helper's iterator the expanded byte as it is, so the
/// first patch goes where the iterator tests it.
fn split_toggle(ix: &Index<'_>, label: &Func<'_>) -> Found<Vec<CodePatch>> {
   let list = label.callers().one("profile roles list")?;
   // 2.0.101989 puts one more function between the section and the caller, and
   // a second caller of the section that never shows a toggle.
   let near = list.callers();
   let sections = near
      .iter()
      .chain(near.callers().iter())
      .map(|func| func.start)
      .collect::<BTreeSet<_>>();
   let mut found = Vec::new();
   for caller in ix
      .funcs(sections.iter().flat_map(|&at| ix.call_sites(at)))
      .iter()
   {
      let steps = caller.flat_steps();
      let mut helper = None;
      for (at, step) in steps.iter().enumerate() {
         let Op::Call(target) = step.op else {
            continue;
         };
         if sections.contains(&target) {
            if let Some((from, shown)) = helper.take() {
               found.push((shown, no_toggle(ix, &steps[from..at])));
            }
         } else if let Some(shown) = ix.function(target).and_then(|func| shown_roles(ix, &func)) {
            helper = Some((at, shown));
         }
      }
   }
   let [(shown, toggle)] = found
      .try_into()
      .map_err(|found: Vec<_>| format!("{} role count helpers, not 1", found.len()))?;
   let [flag, every] = shown?;
   Ok(vec![flag, every, toggle?])
}

/// The most bytes the role count helper takes.
const HELPER: usize = 0x200;

/// The helper's flip of the expanded byte into the collapsed flag, held at
/// the byte as [`collapsed_off`] does, and its select of how many roles show,
/// turned into one that always takes every role, the last select since
/// arm64 selects the flag first. Without a flip, the first patch is
/// [`never_narrows`]. `None` when `func` is no such helper.
fn shown_roles(ix: &Index<'_>, func: &Func<'_>) -> Option<Found<[CodePatch; 2]>> {
   if func.size() > HELPER {
      return None;
   }
   let steps = func.steps();
   let select = steps.iter().rposition(|step| conditional_select(ix, step).is_some())?;
   let flag = if let Some(flip) = steps.iter().position(|step| flips(ix, step)) {
      collapsed_off(ix, &steps, flip.checked_sub(1)?)
   } else {
      if !stores_tested(&steps, select) {
         return None;
      }
      Ok(never_narrows(ix, func)?)
   };
   Some(flag.and_then(|flag| Ok([flag, always_select(ix, &steps, select, true)?])))
}

/// Whether the select at `select` goes by a byte the helper also stores for
/// its iterator.
fn stores_tested(steps: &[Step], select: usize) -> bool {
   let before = &steps[..select];
   let tested = before[select.saturating_sub(NEAR)..]
      .iter()
      .rev()
      .find_map(|step| {
         match step.op {
            Op::Test {
               lhs,
               rhs: Value::Reg(rhs),
               ..
            } if lhs == rhs => Some(lhs),
            Op::Cmp { reg, value: 0 } => Some(reg),
            _ => None,
         }
      });
   tested.is_some_and(|flag| {
      before.iter().any(|step| {
         matches!(step.op, Op::Store { value: Value::Reg(value), size: 1, .. } if value == flag)
      })
   })
}

/// Keeps the iterator two calls below the helper from narrowing the last role
/// shown to the room left beside the toggle, which it does while the byte its
/// closure borrows is 0. x86 compares the byte with 2, which it never holds,
/// and arm64 takes 1 in place of the load. `None` when no single function
/// there branches on such a byte.
fn never_narrows(ix: &Index<'_>, helper: &Func<'_>) -> Option<CodePatch> {
   let sites = helper
      .calls()
      .into_iter()
      .filter_map(|at| ix.function(at))
      .flat_map(|collect| collect.calls())
      .filter_map(|at| ix.function(at))
      .map(|func| func.start)
      .collect::<BTreeSet<_>>()
      .into_iter()
      .filter_map(|at| ix.function(at))
      .flat_map(|func| {
         let steps = func.steps();
         steps
            .iter()
            .enumerate()
            .filter_map(|(at, step)| expanded_test(ix, step, &steps[at + 1..]))
            .collect::<Vec<_>>()
      })
      .collect::<Vec<_>>();
   let [patch] = sites[..] else {
      return None;
   };
   Some(patch)
}

/// The patch for a `step` that tests a borrowed byte for a branch in `after`.
fn expanded_test(ix: &Index<'_>, step: &Step, after: &[Step]) -> Option<CodePatch> {
   match step.op {
      Op::CmpMem {
         base,
         offset: 0,
         size: 1,
         value: 0,
      } if base != ix.isa.sp()
         && after
            .iter()
            .take(2)
            .any(|step| matches!(step.native, Native::X86(Mnemonic::Jne))) =>
      {
         CodePatch::at(ix, step.at + usize::from(step.len) - 1, &[2]).ok()
      },
      Op::Load {
         reg,
         base,
         offset: 0,
         size: 1,
      } if ix.isa == Isa::Aarch64
         && base != ix.isa.sp()
         && matches!(after.first()?.native, Native::Arm64(Insn::Tbz { rt, bit: 0, nonzero: true, .. }) if rt == reg) =>
      {
         let mov = 0x5280_0020 | u32::from(reg);
         CodePatch::at(ix, step.at, &mov.to_le_bytes()).ok()
      },
      _ => None,
   }
}

/// Whether `step` is an x86 `xor` with 1 or an arm64 `eor` with 1.
fn flips(ix: &Index<'_>, step: &Step) -> bool {
   match step.native {
      Native::X86(Mnemonic::Xor) => {
         ix.image.read(step.at + usize::from(step.len) - 1, 1) == Some(&[1][..])
      },
      native => flips_one(native).is_some(),
   }
}

/// How many steps before the toggle state select set the 2. Windows arm64
/// sets it 8 before.
const TWO_REACH: usize = 12;

/// The select in `steps` after the role count helper's call that picks the
/// toggle's state or 2, turned into one that always takes the 2.
fn no_toggle(ix: &Index<'_>, steps: &[Step]) -> Found<CodePatch> {
   let twos = |at: usize| {
      steps[at.saturating_sub(TWO_REACH)..at]
         .iter()
         .filter_map(|step| match step.op {
            Op::Imm { reg, value: 2 } => Some(reg),
            _ => None,
         })
         .collect::<Vec<_>>()
   };
   let sites = steps
      .iter()
      .enumerate()
      .filter_map(|(at, step)| {
         let (dst, picked) = conditional_select(ix, step)?;
         let twos = twos(at);
         let keeps = if ix.isa == Isa::Aarch64 {
            twos.contains(&picked)
         } else {
            twos.contains(&dst)
         };
         keeps.then_some(at)
      })
      .collect::<Vec<_>>();
   let [at] = sites[..] else {
      return Err(format!("{} toggle state selects, not 1", sites.len()));
   };
   always_select(ix, steps, at, false)
}

/// The destination and the register a select takes when its condition holds:
/// an x86 `cmovne`, or an arm64 `csel` and its first source.
fn conditional_select(ix: &Index<'_>, step: &Step) -> Option<(Reg, Reg)> {
   match step.native {
      Native::X86(Mnemonic::Cmovne) => {
         let dst = (0..16).find(|reg| step.writes & 1 << reg != 0)?;
         Some((dst, dst))
      },
      Native::Arm64(_) => {
         let word = u32::from_le_bytes(ix.image.read(step.at, 4)?.try_into().ok()?);
         (word & 0x7FE0_0C00 == 0x1A80_0000)
            .then_some(((word & 0x1F) as Reg, (word >> 5 & 0x1F) as Reg))
      },
      _ => None,
   }
}

/// Patches the select at `at` to always take its first source (arm64, by
/// condition AL), or on x86 to always move (`cmovae`) or never (`cmovo`) when
/// `moves` says so, both of which hold after the `test` that sets its flags.
fn always_select(ix: &Index<'_>, steps: &[Step], at: usize, moves: bool) -> Found<CodePatch> {
   let select = &steps[at];
   if ix.isa == Isa::Aarch64 {
      let word = u32::from_le_bytes(
         ix.image
            .read(select.at, 4)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| format!("{:#x} is unmapped", select.at))?,
      );
      return CodePatch::at(ix, select.at, &(word & !0xF000 | 0xE000).to_le_bytes());
   }
   let flags = steps[..at]
      .iter()
      .rev()
      .take(NEAR)
      .find(|step| matches!(step.native, Native::X86(Mnemonic::Test | Mnemonic::Cmp)));
   if !matches!(flags.map(|step| step.native), Some(Native::X86(Mnemonic::Test))) {
      return Err(format!("no test sets the flags of the cmovne at {:#x}", select.at));
   }
   let opcode = select.at + usize::from(select.len) - 2;
   CodePatch::at(ix, opcode, &[if moves { 0x43 } else { 0x40 }])
}

#[cfg(test)]
mod tests {
   use phoenix_hook::image::Format;

   use super::expanded_test;
   use crate::index::{
      Index,
      Isa,
      op,
      test_image::{
         BASE,
         arm64,
         image,
      },
   };

   #[test]
   fn the_role_iterator_takes_every_role_as_expanded_on_arm64() {
      let patched = |load: u32| {
         let code = [
            load,
            0x3700_006C, // tbnz w12, #0, #12
            0xD503_201F, // nop
            0xD503_201F, // nop
            0xD65F_03C0, // ret
         ];
         arm64(&code, |ix| {
            let steps = ix.func(BASE).unwrap().steps();
            expanded_test(ix, &steps[0], &steps[1..]).map(|patch| (patch.site, patch.patched))
         })
      };
      // ldrb w12, [x22] becomes mov w12, #1
      let mov = 0x5280_002C_u32.to_le_bytes();
      assert_eq!(patched(0x3940_02CC), Some((BASE, mov)));
      // ldrb w12, [x22, #8], no borrowed byte
      assert_eq!(patched(0x3940_22CC), None);
   }

   #[test]
   fn the_role_iterator_takes_every_role_as_expanded_on_x86() {
      let patched = |code: &[u8]| {
         let image = image(Format::Pe, code.to_vec());
         let isa = Isa::X86_64 { win64: true };
         let ix = Index::new(&image, isa);
         let steps = op::decode(&image, isa, BASE, BASE + code.len());
         expanded_test(&ix, &steps[0], &steps[1..]).map(|patch| (patch.site, patch.patched[0]))
      };
      // cmp byte ptr [rbx], 0; movaps xmm1, xmm0; jne +0; ret
      let test = [0x80, 0x3B, 0, 0x0F, 0x28, 0xC8, 0x75, 0, 0xC3];
      assert_eq!(patched(&test), Some((BASE + 2, 2)));
      // je in place of jne, which takes the byte the other way around
      let other = [0x80, 0x3B, 0, 0x0F, 0x28, 0xC8, 0x74, 0, 0xC3];
      assert_eq!(patched(&other), None);
   }
}
