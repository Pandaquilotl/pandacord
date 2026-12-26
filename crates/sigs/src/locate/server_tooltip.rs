//! What draws a server's tooltip in the server list.

use crate::{
   Found,
   index::{
      Index,
      Op,
      flow,
   },
   one,
};

/// The id of the tooltip's sort rows, which only the render gives out. Its
/// lines of text won't do: from 2.0.102225 other parts of the server list show
/// them too.
const SORT: &[u8] = b"guild-tooltip-sort";

/// What draws a server's tooltip.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Tooltip {
   /// `fn(out: &mut Option<AnyElement>, &self, window, cx) -> out`, what the
   /// tooltip shows under its line: who is in the server's voice channels
   /// and streams, or nothing.
   pub render: usize,
   /// Where `self` keeps the server's id.
   pub guild:  isize,
}

/// The tooltip's render, the one function loading `SORT`, and the
/// server id, the one field of `self` it passes to a call.
pub fn tooltip(ix: &Index<'_>) -> Found<Tooltip> {
   let render = ix.func(loader(ix, SORT)?)?;
   render.callers().one("the tooltip render's caller")?;
   let this = ix.isa.slot_arg(0).ok_or("no register for self")?;
   let steps = render.flat_steps();
   let (mut seen, mut loads) = (0, Vec::new());
   // Stub steps keep their own addresses, so steps are counted, not compared.
   flow::follow(ix.isa, &steps, this, |step, holds| {
      seen += 1;
      if let Op::Load {
         reg,
         base,
         offset: offset @ 1..,
         size: 8,
      } = step.op
         && holds(base)
      {
         loads.push((seen, reg, offset));
      }
   });
   let mut passed = loads
      .into_iter()
      .filter(|&(after, id, _)| {
         let mut reaches = false;
         flow::follow(ix.isa, &steps[after..], id, |step, holds| {
            reaches |=
               flow::calls(step) && (1..4).any(|index| ix.isa.arg(index).is_some_and(holds));
         });
         reaches
      })
      .map(|(.., offset)| offset)
      .collect::<Vec<_>>();
   passed.sort_unstable();
   passed.dedup();
   let [guild] = passed[..] else {
      return Err(format!(
         "{:#x} passes fields {passed:#x?} of self to calls",
         render.start
      ));
   };
   crate::locate::entry_hookable(ix, render.start)?;
   Ok(Tooltip {
      render: render.start,
      guild,
   })
}

/// The function loading `id`. Ids sit back to back without a NUL, so this
/// counts loads of the id's first byte, as `counts` does.
fn loader(ix: &Index<'_>, id: &[u8]) -> Found<usize> {
   let name = String::from_utf8_lossy(id);
   let loads = ix
      .text(id)
      .into_iter()
      .flat_map(|at| ix.loads_of(at..at + 1))
      .map(|(site, _)| site)
      .collect::<Vec<_>>();
   let load = one(&format!("{name} load"), &loads)?;
   ix.function(load)
      .map(|func| func.start)
      .ok_or_else(|| format!("the {name} load at {load:#x} is in no function"))
}

#[cfg(test)]
mod tests {
   use super::tooltip;
   use crate::index::test_image::{
      BASE,
      adr,
      arm64_data,
   };

   #[test]
   fn a_tooltip_whose_text_others_show_too_is_found_by_its_rows() {
      const RET: u32 = 0xD65F_03C0;
      const TEXT: usize = 0x2000;
      const ROWS: usize = 0x3000;
      let caller = [0x9400_0007, RET]; // bl render
      let text = [
         0x9100_03FD, // mov x29, sp, which an outlined stub never does
         adr(0, 3, TEXT),
         RET,
      ];
      let row = [0x97FF_FFFD, RET]; // bl text
      let render = [
         0xF940_2001, // ldr x1, [x0, #0x40]
         0x97FF_FFFA, // bl text
         adr(2, 9, ROWS + b"guild-tooltip-affinity-answers".len()),
         RET,
      ];
      let data: [(usize, &[u8]); 2] = [
         (TEXT, b"GUILD_JOIN_REQUEST_STATUS_TOOLTIP_PENDING"),
         (ROWS, b"guild-tooltip-affinity-answersguild-tooltip-sort"),
      ];
      let found = arm64_data(&[&caller, &text, &row, &render], &data, |ix| {
         tooltip(ix).map(|found| (found.render, found.guild))
      });
      assert_eq!(found, Ok((BASE + 4 * 7, 0x40)));
   }
}
