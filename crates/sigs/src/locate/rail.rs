//! What draws the server list's entries.

use phoenix_hook::arm64::Insn;

use crate::{
   Found,
   index::{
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
      elements,
      x86_frame,
   },
   one,
};

/// Home's element id, the server list's first entry.
pub const HOME: &[u8] = b"rail-home";
/// A server folder's element id.
pub const FOLDER: &[u8] = b"rail-folder";
/// A server folder's context menu, whose name the folder's drawing loads.
const FOLDER_MENU: &[u8] = b"folder-menu";
/// The list's element id, which the server list's render names it with.
pub const LIST: &[u8] = b"rail-list";
/// The key Discord kept the open folders under before `guilds_bar`'s, which
/// only the reader that moves them over still names.
const OPEN_FOLDERS: &[u8] = b"tui.rail.open_folders";
/// Where the folder setter and its toggle are written. From build 101652 the
/// [`OPEN_FOLDERS`] reader is gone, and the save both call and the open
/// folders' copy are the functions that panic there.
const FOLDER_SOURCE: &str = "guild_folder_analytics.rs";
/// The list state's source, whose `RefCell` borrow panics `remeasure` names.
const LIST_SOURCE: &str = "virtual_list/state.rs";
/// The places that draw an entry, all in the server list's own code with its
/// `Rail`: the list's closure and two others that look an entry up first,
/// which macOS builds fold into one. Build 101557 draws through five closures,
/// one per kind of entry.
const ENTRY_CALLERS: std::ops::RangeInclusive<usize> = 2..=5;
/// What a hashbrown table's control bytes span past its bucket mask: one, and
/// a group, 16 bytes with SSE2 on x86-64 and 8 on arm64.
const fn ctrl_tail(isa: Isa) -> isize {
   if matches!(isa, Isa::Aarch64) { 9 } else { 17 }
}

/// The server list's `ListState`, and the method that forgets the heights it
/// measured for its entries.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct List {
   /// `fn(out: &mut Div, &Rail, window, cx) -> out`, the server list's render.
   pub render:    usize,
   /// Where `Rail` keeps its `ListState`, a pointer to the box of an
   /// `Rc<RefCell<_>>`.
   pub field:     isize,
   /// Where that box keeps the `RefCell`'s borrow count.
   pub borrow:    isize,
   /// `ListState::remeasure(&self)`, which lays every entry out anew.
   pub remeasure: usize,
}

/// The server list's open folders, and what opens and closes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Folders {
   /// Where `Rail` keeps the ids of its open folders, a
   /// `HashSet<u64, RandomState>`.
   pub expanded: isize,
   /// Where `Rail` keeps the server on screen, an `Option<u64>`.
   pub selected: isize,
   /// `fn(cx) -> &Global`, then `fn(&Global) -> &Store`.
   pub global:   usize,
   pub store:    usize,
   /// `fn(&Store, folder: u64, open: bool)`, which saves the setting. Unlike
   /// the press on a folder it reports nothing to Discord's analytics.
   pub set:      usize,
   /// `fn(&mut Rail, cx)`, which fills [`Self::expanded`] from the setting.
   pub sync:     usize,
}

/// `fn(out: &mut AnyElement, &Rail, index: usize, u32, bool, window, cx) ->
/// out`, which draws the server list's entry `index`: Home first, then the
/// notifications, the servers and the folders.
///
/// It is the one function that loads both Home's and a folder's element ids,
/// with `ENTRY_CALLERS` callers.
pub fn item(ix: &Index<'_>) -> Found<usize> {
   let home = loader(ix, HOME)?;
   let folder = folder_loader(ix)?;
   // Build 2383 draws folders in a callee of the entry's own.
   let outlined = || {
      ix.func(folder)
         .is_ok_and(|folder| folder.callers().iter().all(|caller| caller.start == home))
   };
   if home != folder && !outlined() {
      return Err(format!(
         "Home is drawn by {home:#x} and folders by {folder:#x}"
      ));
   }
   let callers = ix.func(home)?.callers().len();
   if !ENTRY_CALLERS.contains(&callers) {
      return Err(format!(
         "the server list entries have {callers} callers, not {ENTRY_CALLERS:?}"
      ));
   }
   crate::locate::entry_hookable(ix, home)?;
   Ok(home)
}

/// The server list's render, the field its `ListState` sits in and the
/// method that forgets the heights it measured.
///
/// The render calls a few of the list's methods with the field's address.
/// Each opens with the `RefCell`'s borrow check. Among the functions in
/// `LIST_SOURCE`, `remeasure` is the one that borrows the state mutably and
/// fills a table's control bytes with `0xFF`, emptying the heights it keeps.
pub fn list(ix: &Index<'_>) -> Found<List> {
   let render = loader(ix, LIST)?;
   ix.func(render)?
      .callers()
      .one("the server list render's caller")?;
   let this = ix.isa.slot_arg(0).ok_or("no register for self")?;
   let first = ix.isa.arg(0).ok_or("no register for the first argument")?;
   // `first = &self.field`, then a call with it.
   let mut field_arg = None;
   let mut methods = Vec::new();
   flow::follow(
      ix.isa,
      &ix.func(render)?.flat_steps(),
      this,
      |step, holds| {
         match step.op {
            Op::Offset { reg, base, offset } if reg == first && holds(base) => {
               field_arg = Some(offset);
            },
            Op::Call(called) => {
               let target = through_thunk(ix, called);
               if let Some(field) = field_arg.take()
                  && let Some((borrow, ..)) = borrows(ix, target)
               {
                  methods.push((field, borrow, target));
               }
            },
            _ if flow::calls(step) || step.writes & 1 << first != 0 => field_arg = None,
            _ => {},
         }
      },
   );
   let mut fields = methods.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>();
   fields.sort_unstable();
   fields.dedup();
   let (field, borrow) = one("the server list's list field", &fields)?;
   let found = ix
      .source(LIST_SOURCE)
      .iter()
      .filter(|func| {
         borrows(ix, func.start).is_some_and(|(offset, mutable, state)| {
            mutable && offset == borrow && clears(ix, &func.steps(), state)
         })
      })
      .map(|func| func.start)
      .collect::<Vec<usize>>();
   let remeasure = one("the server list's remeasure", &found)?;
   crate::locate::entry_hookable(ix, render)?;
   Ok(List {
      render,
      field,
      borrow,
      remeasure,
   })
}

/// The server list's open folders.
///
/// Three functions read the setting: the toggle a press on a folder runs, the
/// setter, which is the toggle without its analytics call, and a copy for the
/// one function that fills `Rail`'s set.
pub fn folders(ix: &Index<'_>) -> Found<Folders> {
   let (set, copy) = match loader(ix, OPEN_FOLDERS) {
      Ok(reader) => read_by(ix, reader)?,
      Err(err) => {
         saved_by(ix).map_err(|inlined| format!("{err}, and {inlined}"))?
      },
   };
   let sync = only_caller(ix, copy)?;
   let calls = first_calls(ix, sync)?;
   let &[global, store, third] = calls.as_slice() else {
      return Err(format!("{sync:#x} makes only {} calls", calls.len()));
   };
   if through_thunk(ix, third) != copy {
      return Err(format!(
         "{sync:#x} calls {third:#x} before it reads the open folders"
      ));
   }

   let filled = self_offsets(ix, sync, ix.isa.arg(0))?;
   let expanded = one("the open folders' field", &filled)?;
   let folder = folder_loader(ix)?;
   // `Rail` is reloaded past a branch there, so any base counts.
   let first = ix.isa.arg(0);
   let reads = ix.func(folder)?.flat_steps().iter().any(
      |step| matches!(step.op, Op::Offset { reg, offset, .. } if Some(reg) == first && offset == expanded),
   );
   if !reads {
      return Err(format!(
         "{folder:#x} draws folders without self+{expanded:#x}"
      ));
   }
   Ok(Folders {
      expanded,
      selected: selected(ix, folder)?,
      global,
      store,
      set,
      sync,
   })
}

/// The first three calls `func` makes. The store's getter can be `add x0, x0,
/// #0x20; ret`, which [`Func::calls_at`] takes for outlined code.
fn first_calls(ix: &Index<'_>, func: usize) -> Found<Vec<usize>> {
   Ok(ix
      .func(func)?
      .steps()
      .iter()
      .filter_map(|step| {
         match step.op {
            Op::Call(callee) => Some(callee),
            _ => None,
         }
      })
      .take(3)
      .collect())
}

/// The one function calling `func`, itself or through a thunk, as macOS
/// branches far from build 101989.
fn only_caller(ix: &Index<'_>, func: usize) -> Found<usize> {
   let caller = |func: usize| -> Found<usize> {
      let callers = ix.func(func)?.callers();
      Ok(callers.one("what fills the open folders")?.start)
   };
   let direct = caller(func)?;
   if through_thunk(ix, direct) == func {
      caller(direct)
   } else {
      Ok(direct)
   }
}

/// The setter and the copy, among the three callers of the [`OPEN_FOLDERS`]
/// `reader`.
fn read_by(ix: &Index<'_>, reader: usize) -> Found<(usize, usize)> {
   let callers = ix
      .func(reader)?
      .callers()
      .iter()
      .map(|func| (func.start, distinct_calls(func.calls())))
      .collect::<Vec<_>>();
   if callers.len() != 3 {
      return Err(format!(
         "the open folders are read by {} functions, not 3",
         callers.len()
      ));
   }
   let (set, toggle) = one("the folder setter and toggle", &setter_pairs(&callers))?;
   let copies = callers
      .iter()
      .map(|&(func, _)| func)
      .filter(|&func| func != set && func != toggle)
      .collect::<Vec<_>>();
   Ok((set, one("the open folders' copy", &copies)?))
}

/// The setter and the copy on builds that read the setting inline. The copy
/// is the function in [`FOLDER_SOURCE`] whose one caller, the sync, calls it
/// third, after the store's getters.
///
/// From build 101989 the toggle calls the setter and reports by itself, so
/// the setter is the one other function there making all the copy's calls.
/// Before, the setter and the toggle both call one save there, and whatever
/// calls either one then syncs the list.
fn saved_by(ix: &Index<'_>) -> Found<(usize, usize)> {
   let funcs = ix.source(FOLDER_SOURCE);
   let copies = funcs
      .iter()
      .filter_map(|func| {
         let caller = only_caller(ix, func.start).ok()?;
         let third = first_calls(ix, caller).ok()?.get(2).copied()?;
         (through_thunk(ix, third) == func.start).then_some((func.start, caller))
      })
      .collect::<Vec<_>>();
   let (copy, sync) = one("the open folders' copy", &copies)?;
   let reads = ix.func(copy)?.calls();
   let setters = funcs
      .iter()
      .filter(|func| {
         let calls = func.calls();
         func.start != copy && reads.iter().all(|call| calls.contains(call))
      })
      .map(|func| func.start)
      .collect::<Vec<_>>();
   if let [set] = setters[..] {
      return Ok((set, copy));
   }
   let syncs = |func: usize| {
      ix.func(func).is_ok_and(|func| {
         let callers = func.callers();
         !callers.is_empty() && callers.iter().all(|caller| caller.calls().contains(&sync))
      })
   };
   let mut pairs = Vec::new();
   for save in funcs.iter() {
      let callers = save
         .callers()
         .iter()
         .map(|func| (func.start, distinct_calls(func.calls())))
         .collect::<Vec<_>>();
      if callers.len() == 2 {
         pairs.extend(
            setter_pairs(&callers)
               .into_iter()
               .filter(|&(set, toggle)| syncs(set) && syncs(toggle)),
         );
      }
   }
   let (set, _) = one("the folder setter and toggle", &pairs)?;
   Ok((set, copy))
}

/// `calls` sorted, each once.
fn distinct_calls(mut calls: Vec<usize>) -> Vec<usize> {
   calls.sort_unstable();
   calls.dedup();
   calls
}

/// The (setter, toggle) pairs among `funcs`: the toggle makes the setter's
/// calls and one more, the analytics report.
fn setter_pairs(funcs: &[(usize, Vec<usize>)]) -> Vec<(usize, usize)> {
   let mut pairs = Vec::new();
   for (set, calls) in funcs {
      for (toggle, more) in funcs {
         if more.len() == calls.len() + 1 && calls.iter().all(|call| more.contains(call)) {
            pairs.push((*set, *toggle));
         }
      }
   }
   pairs
}

/// What draws a server or a folder of the server list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FolderRow {
   /// `fn(out: &mut AnyElement, &Rail, index: usize, row: Row, u32, bool,
   /// window, cx) -> out`, whose `row` starts with `usize::MAX` for a server.
   pub draw:    usize,
   /// Where a folder's `row` keeps its id.
   pub id:      isize,
   /// `fn(out, id: ElementId, open: bool, window, cx, ..) -> out`, how far the
   /// folder is open, animated. It keeps that for each `id` in the window, a
   /// `NamedInteger` whose integer is [`Self::key`] bytes in.
   pub slide:   usize,
   pub key:     usize,
   /// `NamedInteger`'s tag, an `ElementId`'s first byte.
   pub tag:     u8,
   /// `fn(out, window, cx, folder: &u64, &progress) -> out`, which tells the
   /// folder's servers how far it is open. Build 101652 passes the view's id,
   /// two `u32`s, before the window and drops `cx`.
   pub publish: usize,
   /// Which of [`Self::publish`]'s arguments, `out` first, is the folder:
   /// 3, or 4 from build 101652.
   pub folder:  usize,
   /// `fn(window, cx, &[&settled, folder: &u64, &open])`, which tells them
   /// whether it is done. It takes what [`Self::publish`] does between `out`
   /// and the folder, then the state, so the state is argument `folder - 1`.
   pub settle:  usize,
}

/// Finds [`FolderRow`], on builds that draw folders outside [`item`].
///
/// The id is what the set of open folders is asked about: its second argument
/// points at a stack slot, which an earlier load of a whole word filled.
pub fn folder_row(ix: &Index<'_>) -> Found<FolderRow> {
   let expanded = folders(ix)?.expanded;
   let draw = folder_loader(ix)?;
   if draw == item(ix)? {
      return Err(format!("{draw:#x} draws folders with the other entries"));
   }
   let (set, id) = (ix.isa.arg(0), ix.isa.arg(1));
   let steps = ix.func(draw)?.flat_steps();
   let asked = steps
      .iter()
      .position(|step| {
         matches!(step.op, Op::Offset { reg, offset, .. } if Some(reg) == set && offset == expanded)
      })
      .ok_or_else(|| format!("{draw:#x} never asks whether a folder is open"))?;
   let slot = steps[asked..]
      .iter()
      .take_while(|step| !matches!(step.op, Op::Call(_)))
      .find_map(|step| {
         match step.op {
            Op::Offset { reg, base, offset } if Some(reg) == id => Some((base, offset)),
            _ => None,
         }
      })
      .ok_or_else(|| format!("{draw:#x} asks about no folder on its stack"))?;
   let mut loads = steps[..asked]
      .windows(2)
      .filter_map(|pair| {
         match (&pair[0].op, &pair[1].op) {
            (
               &Op::Load {
                  reg,
                  offset: from,
                  size: 8,
                  ..
               },
               &Op::Store {
                  value: Value::Reg(value),
                  base,
                  offset,
                  size: 8,
               },
            ) if value == reg && (base, offset) == slot => Some(from),
            _ => None,
         }
      })
      .collect::<Vec<_>>();
   loads.dedup();
   // The name fills the id from its place to the end, so the integer sits
   // between it and the tag.
   let (tag, name) = elements::element_layout(ix)?.names[1];
   let key = size_of::<u64>();
   if name != key * 2 {
      return Err(format!("a NamedInteger keeps its name at {name:#x}"));
   }
   // The name before the slide. Build 101652 names another element first, so
   // the first name followed by the three calls counts.
   let (slide, publish, folder, settle) = steps[asked..]
      .iter()
      .enumerate()
      .filter(|&(at, _)| names(ix, &steps[asked..], at, tag))
      .find_map(|(at, _)| folder_calls(ix, &steps[asked + at..], slot))
      .ok_or_else(|| format!("{draw:#x} publishes no folder"))?;
   if !(2..=5).contains(&folder) {
      return Err(format!("{publish:#x} takes the folder as argument {folder}"));
   }
   for func in [slide, publish, settle] {
      let caller = ix
         .func(func)?
         .callers()
         .one("a step of a folder's drawing")?
         .start;
      if caller != draw {
         return Err(format!("{func:#x} is called by {caller:#x}, not {draw:#x}"));
      }
   }
   for func in [draw, slide, publish, settle] {
      crate::locate::entry_hookable(ix, func)?;
   }
   Ok(FolderRow {
      draw,
      id: one("the folder id in a row", &loads)?,
      slide,
      key,
      tag,
      publish,
      folder,
      settle,
   })
}

/// Whether step `at` writes a `NamedInteger`'s tag, itself or in the
/// constructor it calls, as 101321 does on Linux.
fn names(ix: &Index<'_>, steps: &[Step], at: usize, tag: u8) -> bool {
   const CTOR: usize = 0x100;
   match steps[at].op {
      Op::Call(callee) => {
         ix.func(callee).is_ok_and(|func| {
            let steps = func.steps();
            func.size() <= CTOR
               && (0..steps.len()).any(|at| {
                  matches!(steps[at].op, Op::Store { offset: 0, .. }) && writes(&steps, at, tag)
               })
         })
      },
      _ => writes(steps, at, tag),
   }
}

/// Whether step `at` stores the byte `value`, which arm64 loads into a
/// register just before.
fn writes(steps: &[Step], at: usize, value: u8) -> bool {
   let value = u64::from(value);
   match steps[at].op {
      Op::Store {
         value: Value::Imm(stored),
         size: 1,
         ..
      } => stored == value,
      Op::Store {
         value: Value::Reg(from),
         size: 1,
         ..
      } => at > 0 && steps[at - 1].op == Op::Imm { reg: from, value },
      _ => false,
   }
}

/// The slide, the publish, which of its arguments is the folder, and the
/// settle: the first three calls in `steps` to functions only one caller
/// calls, the last two each handed the folder's `slot`. Shared helpers in
/// between, like the window's getter build 101652 calls, do not count.
fn folder_calls(
   ix: &Index<'_>,
   steps: &[Step],
   slot: (Reg, isize),
) -> Option<(usize, usize, usize, usize)> {
   let sp = ix.isa.sp();
   // What a call pushes over the caller's stack arguments.
   let pushed = match ix.isa {
      Isa::X86_64 { .. } => isize::try_from(ix.image.pointer_width).ok()?,
      Isa::Aarch64 | Isa::Thumb2 => 0,
   };
   let mut calls = Vec::new();
   let mut given = None;
   let mut stacked = None;
   for step in steps {
      match step.op {
         Op::Offset { reg, base, offset } if (base, offset) == slot => {
            given = Some(reg);
            stacked = None;
         },
         Op::Store {
            value: Value::Reg(value),
            base,
            offset,
            ..
         } if Some(value) == given && base == sp => {
            stacked = crate::locate::stack_arg(ix, offset + pushed);
         },
         Op::Call(callee) => {
            if ix.func(callee).is_ok_and(|func| func.callers().len() > 1) {
               continue;
            }
            let arg = given.take().map(|reg| {
               stacked.take().or_else(|| {
                  (0..8)
                     .find(|&n| ix.isa.slot_arg(n) == Some(reg))
                     .map(|n| n + 1)
               })
            });
            calls.push((callee, arg));
            if calls.len() == 3 {
               break;
            }
         },
         _ => {},
      }
   }
   match *calls.as_slice() {
      [(slide, None), (publish, Some(Some(folder))), (settle, Some(_))] => {
         Some((slide, publish, folder, settle))
      },
      _ => None,
   }
}

/// The distinct fields `func` takes the address of through `this`.
fn self_offsets(ix: &Index<'_>, func: usize, this: Option<Reg>) -> Found<Vec<isize>> {
   let this = this.ok_or("no register for self")?;
   let mut found = Vec::new();
   flow::follow(ix.isa, &ix.func(func)?.flat_steps(), this, |step, holds| {
      if let Op::Offset { base, offset, .. } = step.op
         && holds(base)
      {
         found.push(offset);
      }
   });
   found.sort_unstable();
   found.dedup();
   Ok(found)
}

/// Where `Rail` keeps the server on screen: the tag and the id that `folder`,
/// which draws a folder, loads from it first.
fn selected(ix: &Index<'_>, folder: usize) -> Found<isize> {
   let this = ix.isa.slot_arg(0).ok_or("no register for self")?;
   let steps = ix.func(folder)?.flat_steps();
   // Build 101652 clones two `Arc`s first, past checks that branch, so the
   // first two loads count wherever they come.
   let mut loads = Vec::new();
   flow::follow(ix.isa, &steps, this, |step, holds| {
      match step.op {
         Op::Load {
            base,
            offset,
            size: 8,
            ..
         } if holds(base) => loads.push(offset),
         Op::LoadPair {
            base,
            offset,
            size: 8,
            ..
         } if holds(base) => loads.extend([offset, offset + 8]),
         _ => {},
      }
   });
   match loads.get(..2) {
      Some(&[tag, id]) if id == tag + 8 => Ok(tag),
      _ => Err(format!("a folder first loads {:x?} from self", &loads[..loads.len().min(2)])),
   }
}

/// Where a method of a `ListState` keeps its `RefCell`'s borrow count,
/// whether it borrows mutably, and the register holding the state: `s =
/// [self]`, then `[s+b]` checked against 0 and set to -1, or loaded and
/// checked against `isize::MAX`. Both checks read through `s`, so they stop at
/// its first write or call.
fn borrows(ix: &Index<'_>, func: usize) -> Option<(isize, bool, Reg)> {
   let first = ix.isa.arg(0)?;
   let head = ix.func(func).ok()?.head(24);
   let at = head.iter().position(
      |step| matches!(step.op, Op::Load { base, offset: 0, size: 8, .. } if base == first),
   )?;
   let Op::Load { reg: state, .. } = head[at].op else {
      return None;
   };
   let rest = until_written(&head[at + 1..head.len().min(at + 6)], state);
   if let Op::CmpMem {
      base,
      offset,
      size: 8,
      value: 0,
   } = rest.first()?.op
      && base == state
      && rest.iter().any(|step| {
         step.op
            == Op::Store {
               value: Value::Imm(u64::MAX),
               base: state,
               offset,
               size: 8,
            }
      })
   {
      return Some((offset, true, state));
   }
   // arm64 may load the `isize::MAX` it compares with before the count.
   let count_at = rest
      .iter()
      .position(|step| matches!(step.op, Op::Load { base, size: 8, .. } if base == state))?;
   let Op::Load {
      reg: count, offset, ..
   } = rest[count_at].op
   else {
      return None;
   };
   if compared_to_max(ix, rest, count_at, count) {
      Some((offset, false, state))
   } else if taken_if_zero(&rest[count_at + 1..], count, state, offset) {
      Some((offset, true, state))
   } else {
      None
   }
}

/// Whether arm64 code takes the borrow count `[state + offset]` it loaded into
/// `count`: `cbnz count` away, then -1 stored back through a register.
fn taken_if_zero(steps: &[Step], count: Reg, state: Reg, offset: isize) -> bool {
   let Some((first, rest)) = steps.split_first() else {
      return false;
   };
   matches!(first.native, Native::Arm64(Insn::Cbz { rt, nonzero: true, .. }) if rt == count)
      && rest.windows(2).any(|pair| {
         matches!(pair[0].op, Op::Imm { reg, value: u64::MAX }
            if pair[1].op == Op::Store { value: Value::Reg(reg), base: state, offset, size: 8 })
      })
}

/// Whether `count`, loaded at `steps[count_at]`, is compared with
/// `isize::MAX` set in another register, before either changes.
fn compared_to_max(ix: &Index<'_>, steps: &[Step], count_at: usize, count: Reg) -> bool {
   let after = until_written(&steps[count_at + 1..], count);
   after.iter().enumerate().any(|(at, cmp)| {
      let before = &steps[..count_at + 1 + at];
      before.iter().enumerate().any(|(set, step)| {
         matches!(step.op, Op::Imm { reg: max, value } if value == isize::MAX as u64
            && before[set + 1..].iter().all(|step| step.writes & 1 << max == 0)
            && compares(ix, cmp, count, max))
      })
   })
}

/// Whether `step` is a `cmp` of registers `a` and `b`, either way round.
fn compares(ix: &Index<'_>, step: &Step, a: Reg, b: Reg) -> bool {
   use iced_x86::{
      Decoder,
      DecoderOptions,
      Mnemonic,
      Register,
   };
   let operands = match step.native {
      Native::Arm64(Insn::CmpReg { rn, rm, wide: true }) => (Some(rn), Some(rm)),
      Native::X86(Mnemonic::Cmp) => {
         let Some(code) = ix.image.read(step.at, usize::from(step.len)) else {
            return false;
         };
         let insn = Decoder::with_ip(64, code, step.at as u64, DecoderOptions::NONE).decode();
         let gpr = |register: Register| {
            let full = register.full_register();
            Some(full)
               .filter(|full| full.is_gpr64())
               .and_then(|full| Reg::try_from(full.number()).ok())
         };
         (gpr(insn.op0_register()), gpr(insn.op1_register()))
      },
      _ => return false,
   };
   operands == (Some(a), Some(b)) || operands == (Some(b), Some(a))
}

/// Whether `steps` empty a hashbrown table kept in the state, as
/// `RawTable::clear` does: `memset(ctrl, 0xFF, bucket_mask + ctrl_tail)` with
/// `ctrl = [s + c]` and `bucket_mask = [s + c + 8]`, `s` the borrowed state.
/// `s` holds the state from the borrow to the call, with no call before it, and
/// each argument keeps its value until the call.
fn clears(ix: &Index<'_>, steps: &[Step], state: Reg) -> bool {
   let (Some(first), Some(table), Some(fill), Some(len)) =
      (ix.isa.arg(0), ix.isa.arg(0), ix.isa.arg(1), ix.isa.arg(2))
   else {
      return false;
   };
   let Some(borrow) = steps.iter().position(|step| {
      matches!(step.op, Op::Load { reg, base, offset: 0, size: 8 } if reg == state && base == first)
   }) else {
      return false;
   };
   let kept = |from: usize, to: usize, reg: Reg| {
      steps[from + 1..to]
         .iter()
         .all(|step| step.writes & 1 << reg == 0)
   };
   steps.iter().enumerate().skip(borrow + 1).any(|(at, step)| {
      if !matches!(step.op, Op::Imm { reg, value: 0xFF } if reg == fill) {
         return false;
      }
      let Some(call) = steps[at + 1..steps.len().min(at + 5)]
         .iter()
         .position(flow::calls)
         .map(|after| at + 1 + after)
      else {
         return false;
      };
      if steps[borrow + 1..call].iter().any(flow::calls) || !kept(borrow, call, state) {
         return false;
      }
      let from = at.saturating_sub(8).max(borrow + 1);
      let find = |want: &dyn Fn(Op) -> bool| (from..call).rev().find(|&i| want(steps[i].op));
      let Some(ctrl_at) = find(
         &|op| matches!(op, Op::Load { reg, base, size: 8, .. } if reg == table && base == state),
      ) else {
         return false;
      };
      let Op::Load { offset: ctrl, .. } = steps[ctrl_at].op else {
         return false;
      };
      let Some(len_at) = find(
         &|op| matches!(op, Op::Offset { reg, offset, .. } if reg == len && offset == ctrl_tail(ix.isa)),
      ) else {
         return false;
      };
      let Op::Offset { base: mask, .. } = steps[len_at].op else {
         return false;
      };
      let Some(mask_at) = (from..len_at).rev().find(|&i| {
         steps[i].op
            == Op::Load {
               reg:    mask,
               base:   state,
               offset: ctrl + 8,
               size:   8,
            }
      }) else {
         return false;
      };
      kept(ctrl_at, call, table)
         && kept(len_at, call, len)
         && kept(at, call, fill)
         && kept(mask_at, len_at, mask)
   })
}

/// Where the `jmp [slot]` thunk at `target` leads, or `target` itself.
fn through_thunk(ix: &Index<'_>, target: usize) -> usize {
   let Ok(func) = ix.func(target) else {
      return target;
   };
   // macOS thunks open `push rbp; mov rbp, rsp; pop rbp` before the jump.
   let head = func.head(4);
   let jump = match x86_frame(ix, &head) {
      0 => head.first(),
      frame => {
         head
            .get(frame + 1)
            .filter(|_| ix.image.read(head[frame].at, 1) == Some(&[0x5D][..]))
      },
   };
   match jump.map(|step| step.op) {
      Some(Op::Jump(tail)) if !(func.start..func.end).contains(&tail) => tail,
      _ => target,
   }
}

/// `steps` up to the first call or write to `reg`.
fn until_written(steps: &[Step], reg: Reg) -> &[Step] {
   let end = steps
      .iter()
      .position(|step| flow::calls(step) || step.writes & 1 << reg != 0)
      .unwrap_or(steps.len());
   &steps[..end]
}

/// The one function drawing a folder. 2.0.102213 reads every entry's id from a
/// table, so no code loads [`FOLDER`] and the folder's menu names it.
pub(crate) fn folder_loader(ix: &Index<'_>) -> Found<usize> {
   loader(ix, FOLDER).or_else(|err| {
      loader(ix, FOLDER_MENU).map_err(|menu| format!("{err}, and {menu}"))
   })
}

/// The one function loading `key`. Ids sit back to back without a NUL, so
/// this counts loads of the id's first byte, as `counts` does.
pub(crate) fn loader(ix: &Index<'_>, key: &[u8]) -> Found<usize> {
   let name = String::from_utf8_lossy(key);
   let mut funcs = ix
      .text(key)
      .into_iter()
      .flat_map(|at| ix.loads_of(at..at + 1))
      .map(|(site, _)| {
         ix.function(site)
            .map(|func| func.start)
            .ok_or_else(|| format!("the {name} load at {site:#x} is in no function"))
      })
      .collect::<Found<Vec<_>>>()?;
   funcs.sort_unstable();
   funcs.dedup();
   one(&format!("{name} loader"), &funcs)
}

#[cfg(test)]
mod tests {
   use super::folder_loader;
   use crate::index::test_image::{
      BASE,
      adr,
      arm64_data,
   };

   #[test]
   fn a_folder_whose_id_sits_in_a_table_is_found_by_its_menu() {
      const RET: u32 = 0xD65F_03C0;
      const IDS: usize = 0x2000;
      const MENU: usize = 0x3000;
      let other = [adr(0, 0, IDS), RET];
      let folder = [adr(0, 2, MENU), RET];
      let data: [(usize, &[u8]); 2] = [(IDS, b"rail-dmrail-folder"), (MENU, b"folder-menu")];
      let found = arm64_data(&[&other, &folder], &data, folder_loader);
      assert_eq!(found, Ok(BASE + 4 * other.len()));
   }
}
