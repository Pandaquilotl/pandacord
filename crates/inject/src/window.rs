//! Pandacord's own window, which every question, notice and progress bar of the
//! launcher shows in. One window opens at the first page and stays until the
//! launcher is done, so going from page to page never blinks.
//!
//! The text and buttons are Windows' own controls, drawn here: the keyboard
//! and screen readers work as in any dialog.

use std::{
   cell::{
      Cell,
      RefCell,
   },
   ffi::c_void,
   ptr::{
      null,
      null_mut,
   },
   sync::{
      PoisonError,
      atomic::{
         AtomicBool,
         Ordering,
      },
   },
};

use crate::install::Progress;

type Handle = *mut c_void;

/// How a page's item looks and where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
   /// The page's main action, as wide as the window.
   Hero,
   /// A line of the list: a title, then a note after a newline.
   Row,
   /// A line of the list with a switch.
   Switch(bool),
   /// The filled button at the bottom right.
   Main,
   /// A quiet button left of [`Self::Main`].
   Plain,
   /// Quiet text at the bottom left, for what can't be undone.
   Danger,
}

pub struct Item {
   pub label: String,
   pub look:  Look,
}

impl Item {
   pub fn new(look: Look, label: impl Into<String>) -> Self {
      Self {
         label: label.into(),
         look,
      }
   }
}

pub struct Page {
   pub title: String,
   pub text:  String,
   pub items: Vec<Item>,
}

/// What the user did with a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
   Picked(usize),
   Closed,
   /// Windows gave no window to ask in.
   NoWindow,
}

/// Colors as Windows takes them, `0x00BBGGRR`.
mod color {
   pub const BACK: u32 = rgb(0x17, 0x19, 0x17);
   pub const CARD: u32 = rgb(0x22, 0x25, 0x22);
   pub const HOVER: u32 = rgb(0x2C, 0x30, 0x2B);
   pub const PRESSED: u32 = rgb(0x27, 0x2A, 0x26);
   pub const LINE: u32 = rgb(0x33, 0x37, 0x32);
   pub const TEXT: u32 = rgb(0xF2, 0xF4, 0xF0);
   pub const MUTED: u32 = rgb(0xA6, 0xAC, 0xA3);
   /// The green of Pandacord's icon.
   pub const GREEN: u32 = rgb(0xA7, 0xCC, 0x7A);
   pub const GREEN_HOVER: u32 = rgb(0xB6, 0xD8, 0x8C);
   pub const GREEN_PRESSED: u32 = rgb(0x95, 0xBA, 0x69);
   pub const ON_GREEN: u32 = rgb(0x15, 0x1B, 0x0E);
   pub const KNOB_OFF: u32 = rgb(0x8B, 0x91, 0x88);
   pub const RED: u32 = rgb(0xF0, 0x8A, 0x7E);

   const fn rgb(red: u8, green: u8, blue: u8) -> u32 {
      red as u32 | (green as u32) << 8 | (blue as u32) << 16
   }

   /// `color` as GDI+ takes it, opaque `0xAARRGGBB`.
   pub const fn argb(color: u32) -> u32 {
      0xFF00_0000 | (color & 0xFF) << 16 | color & 0xFF00 | color >> 16 & 0xFF
   }
}

/// Sizes at 96 dots per inch.
mod size {
   pub const WIDTH: i32 = 468;
   pub const EDGE: i32 = 24;
   pub const ICON: i32 = 44;
   pub const GAP: i32 = 16;
   pub const BUTTON: i32 = 36;
   pub const HERO: i32 = 46;
   /// Room at the right of a row for its arrow or switch.
   pub const TAIL: i32 = 64;
   pub const PAD: i32 = 16;
   pub const RADIUS: i32 = 10;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Rect {
   left:   i32,
   top:    i32,
   right:  i32,
   bottom: i32,
}

impl Rect {
   const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
      Self {
         left,
         top,
         right: left + width,
         bottom: top + height,
      }
   }

   const fn width(self) -> i32 {
      self.right - self.left
   }

   const fn height(self) -> i32 {
      self.bottom - self.top
   }
}

#[repr(C)]
struct Class {
   size:       u32,
   style:      u32,
   procedure:  Procedure,
   extra:      i32,
   window:     i32,
   instance:   Handle,
   icon:       Handle,
   cursor:     Handle,
   background: Handle,
   menu:       *const u16,
   name:       *const u16,
   small_icon: Handle,
}

#[repr(C)]
struct Message {
   window:  Handle,
   id:      u32,
   wparam:  usize,
   lparam:  isize,
   time:    u32,
   point:   [i32; 2],
   private: u32,
}

#[repr(C)]
struct Paint {
   dc:       Handle,
   erase:    i32,
   area:     Rect,
   restore:  i32,
   update:   i32,
   reserved: [u8; 32],
}

/// `DRAWITEMSTRUCT`.
#[repr(C)]
struct DrawItem {
   kind:   u32,
   id:     u32,
   item:   u32,
   action: u32,
   state:  u32,
   window: Handle,
   dc:     Handle,
   area:   Rect,
   data:   usize,
}

#[repr(C)]
struct TrackMouse {
   size:   u32,
   flags:  u32,
   window: Handle,
   hover:  u32,
}

#[repr(C)]
struct Monitor {
   size:  u32,
   whole: Rect,
   work:  Rect,
   flags: u32,
}

#[repr(C)]
struct PlusInput {
   version:   u32,
   debug:     *const c_void,
   no_thread: i32,
   no_codecs: i32,
}

type Procedure = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[link(name = "kernel32")]
unsafe extern "system" {
   fn FindResourceW(module: Handle, name: usize, kind: usize) -> Handle;
   fn GetModuleHandleW(name: *const u16) -> Handle;
   fn GetTickCount() -> u32;
   fn LoadResource(module: Handle, resource: Handle) -> Handle;
   fn LockResource(data: Handle) -> *const u8;
   fn SizeofResource(module: Handle, resource: Handle) -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
   fn AdjustWindowRectEx(area: *mut Rect, style: u32, menu: i32, extended: u32) -> i32;
   fn BeginPaint(window: Handle, paint: *mut Paint) -> Handle;
   fn CallWindowProcW(old: usize, window: Handle, id: u32, wparam: usize, lparam: isize) -> isize;
   fn CreateWindowExW(
      extended: u32,
      class: *const u16,
      name: *const u16,
      style: u32,
      left: i32,
      top: i32,
      width: i32,
      height: i32,
      parent: Handle,
      menu: Handle,
      instance: Handle,
      data: *const c_void,
   ) -> Handle;
   fn DefWindowProcW(window: Handle, id: u32, wparam: usize, lparam: isize) -> isize;
   fn DestroyWindow(window: Handle) -> i32;
   fn DispatchMessageW(message: *const Message) -> isize;
   fn DrawTextW(dc: Handle, text: *const u16, len: i32, area: *mut Rect, format: u32) -> i32;
   fn EndPaint(window: Handle, paint: *const Paint) -> i32;
   fn FillRect(dc: Handle, area: *const Rect, brush: Handle) -> i32;
   fn GetClientRect(window: Handle, area: *mut Rect) -> i32;
   fn GetDC(window: Handle) -> Handle;
   fn GetFocus() -> Handle;
   fn GetMessageW(message: *mut Message, window: Handle, first: u32, last: u32) -> i32;
   fn GetMonitorInfoW(monitor: Handle, info: *mut Monitor) -> i32;
   fn GetWindowRect(window: Handle, area: *mut Rect) -> i32;
   fn InvalidateRect(window: Handle, area: *const Rect, erase: i32) -> i32;
   fn IsDialogMessageW(window: Handle, message: *const Message) -> i32;
   fn IsWindowVisible(window: Handle) -> i32;
   fn KillTimer(window: Handle, id: usize) -> i32;
   fn LoadCursorW(module: Handle, name: usize) -> Handle;
   fn LoadIconW(module: Handle, name: usize) -> Handle;
   fn MonitorFromWindow(window: Handle, default: u32) -> Handle;
   fn RegisterClassExW(class: *const Class) -> u16;
   fn ReleaseDC(window: Handle, dc: Handle) -> i32;
   fn SendMessageW(window: Handle, id: u32, wparam: usize, lparam: isize) -> isize;
   fn SetFocus(window: Handle) -> Handle;
   fn SetForegroundWindow(window: Handle) -> i32;
   fn SetTimer(window: Handle, id: usize, millis: u32, function: *const c_void) -> usize;
   fn SetWindowLongPtrW(window: Handle, index: i32, value: isize) -> isize;
   fn SetWindowPos(
      window: Handle,
      after: Handle,
      left: i32,
      top: i32,
      width: i32,
      height: i32,
      flags: u32,
   ) -> i32;
   fn SetWindowTextW(window: Handle, text: *const u16) -> i32;
   fn ShowWindow(window: Handle, command: i32) -> i32;
   fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
   fn TranslateMessage(message: *const Message) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
   fn BitBlt(
      to: Handle,
      left: i32,
      top: i32,
      width: i32,
      height: i32,
      from: Handle,
      from_left: i32,
      from_top: i32,
      operation: u32,
   ) -> i32;
   fn CreateCompatibleBitmap(dc: Handle, width: i32, height: i32) -> Handle;
   fn CreateCompatibleDC(dc: Handle) -> Handle;
   fn CreateFontW(
      height: i32,
      width: i32,
      escapement: i32,
      orientation: i32,
      weight: i32,
      italic: u32,
      underline: u32,
      strike: u32,
      charset: u32,
      precision: u32,
      clip: u32,
      quality: u32,
      family: u32,
      face: *const u16,
   ) -> Handle;
   fn CreateSolidBrush(color: u32) -> Handle;
   fn DeleteDC(dc: Handle) -> i32;
   fn DeleteObject(object: Handle) -> i32;
   fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
   fn SelectObject(dc: Handle, object: Handle) -> Handle;
   fn SetBkColor(dc: Handle, color: u32) -> u32;
   fn SetBkMode(dc: Handle, mode: i32) -> i32;
   fn SetTextColor(dc: Handle, color: u32) -> u32;
}

#[link(name = "gdiplus")]
unsafe extern "system" {
   fn GdiplusStartup(token: *mut usize, input: *const PlusInput, output: *mut c_void) -> i32;
   fn GdipAddPathArc(path: Handle, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
   fn GdipClosePathFigure(path: Handle) -> i32;
   fn GdipCreateBitmapFromStream(stream: Handle, bitmap: *mut Handle) -> i32;
   fn GdipCreateFromHDC(dc: Handle, graphics: *mut Handle) -> i32;
   fn GdipCreatePath(fill: i32, path: *mut Handle) -> i32;
   fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut Handle) -> i32;
   fn GdipCreateSolidFill(color: u32, brush: *mut Handle) -> i32;
   fn GdipDeleteBrush(brush: Handle) -> i32;
   fn GdipDeleteGraphics(graphics: Handle) -> i32;
   fn GdipDeletePath(path: Handle) -> i32;
   fn GdipDeletePen(pen: Handle) -> i32;
   fn GdipDrawImageRect(graphics: Handle, image: Handle, x: f32, y: f32, w: f32, h: f32) -> i32;
   fn GdipDrawLine(graphics: Handle, pen: Handle, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
   fn GdipDrawPath(graphics: Handle, pen: Handle, path: Handle) -> i32;
   fn GdipFillPath(graphics: Handle, brush: Handle, path: Handle) -> i32;
   fn GdipSetInterpolationMode(graphics: Handle, mode: i32) -> i32;
   fn GdipSetPenEndCap(pen: Handle, cap: i32) -> i32;
   fn GdipSetPenStartCap(pen: Handle, cap: i32) -> i32;
   fn GdipSetPixelOffsetMode(graphics: Handle, mode: i32) -> i32;
   fn GdipSetSmoothingMode(graphics: Handle, mode: i32) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
   fn DwmSetWindowAttribute(window: Handle, attribute: u32, value: *const u32, size: u32) -> i32;
}

#[link(name = "shlwapi")]
unsafe extern "system" {
   fn SHCreateMemStream(bytes: *const u8, len: u32) -> Handle;
}

const STYLE: u32 = 0x00CA_0000 | 0x0200_0000;
const CLASS: &str = "PandacordWindow";
const TIMER: usize = 1;
/// The first item's control ID, past the IDs dialogs reserve.
const FIRST: i32 = 100;

/// `DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL`, the last to break a path that
/// is wider than its line.
const DT_WRAP: u32 = 0x10 | 0x800 | 0x2000;
const DT_LINE: u32 = 0x4 | 0x20 | 0x800;
const DT_MEASURE: u32 = 0x400;
const DT_CENTER: u32 = 0x1;

#[derive(Clone, Copy)]
struct Fonts {
   title: Handle,
   text:  Handle,
   strong: Handle,
   note:  Handle,
}

impl Default for Fonts {
   fn default() -> Self {
      Self {
         title:  null_mut(),
         text:   null_mut(),
         strong: null_mut(),
         note:   null_mut(),
      }
   }
}

/// A control on the page.
#[derive(Clone)]
struct Control {
   window: Handle,
   /// `None` for text.
   look:   Option<Look>,
   label:  String,
   color:  u32,
   /// A line above it, for every row of a list but the first.
   first:  bool,
   last:   bool,
}

/// The window and what it shows. Windows calls [`procedure`] back in the
/// middle of most of its functions, so nothing here stays borrowed over one.
#[derive(Default)]
struct Ui {
   window:   Cell<Option<Handle>>,
   dpi:      Cell<i32>,
   fonts:    Cell<Fonts>,
   icon:     Cell<Option<Handle>>,
   controls: RefCell<Vec<Control>>,
   /// The progress bar's place, and how far it is out of 1000.
   bar:      Cell<Option<(Rect, u32)>>,
   hot:      Cell<Option<Handle>>,
   choice:   Cell<Option<Choice>>,
   rescaled: Cell<bool>,
   /// What Windows' buttons ran before [`button`].
   buttons:  Cell<usize>,
}

thread_local! {
   static UI: Ui = Ui::default();
}

/// Shows `page` and waits for the user.
pub fn show(page: &Page) -> Choice {
   UI.with(|ui| {
      if !ui.open() {
         return Choice::NoWindow;
      }
      ui.choice.set(None);
      ui.lay_out(page, false);
      ui.wait(|_| {}, || ui.lay_out(page, false))
   })
}

/// Shows how `progress` goes under `title` until `finished`. True when the user
/// canceled first.
pub fn watch(title: &str, progress: &Progress, finished: &AtomicBool) -> bool {
   let page = Page {
      title: title.to_owned(),
      text:  "Getting ready...".to_owned(),
      items: vec![Item::new(Look::Plain, "Cancel")],
   };
   UI.with(|ui| {
      if !ui.open() {
         return false;
      }
      ui.choice.set(None);
      ui.lay_out(&page, true);
      let mut shown = String::new();
      // SAFETY: this thread's window.
      unsafe { SetTimer(ui.handle(), TIMER, 40, null()) };
      let canceled = Cell::new(true);
      ui.wait(
         |ui| {
            if finished.load(Ordering::Acquire) {
               canceled.set(false);
               ui.choice.set(Some(Choice::Closed));
               return;
            }
            let text = progress
               .text
               .lock()
               .unwrap_or_else(PoisonError::into_inner)
               .clone();
            if !text.is_empty() && text != shown {
               // The text under the title is the page's second control.
               let label = ui.controls.borrow().get(1).map(|control| control.window);
               if let Some(label) = label {
                  // SAFETY: this window's control and a NUL-terminated text.
                  unsafe { SetWindowTextW(label, wide(&text).as_ptr()) };
               }
               shown = text;
            }
            if let Some((area, _)) = ui.bar.get() {
               ui.bar
                  .set(Some((area, progress.permille.load(Ordering::Relaxed))));
               // SAFETY: this thread's window.
               unsafe { InvalidateRect(ui.handle(), &raw const area, 0) };
            }
         },
         || ui.lay_out(&page, true),
      );
      // SAFETY: the timer set above.
      unsafe { KillTimer(ui.handle(), TIMER) };
      ui.bar.set(None);
      canceled.get()
   })
}

/// Closes the window, before Discord opens its own.
pub fn close() {
   UI.with(|ui| {
      if let Some(window) = ui.window.take() {
         ui.controls.borrow_mut().clear();
         // SAFETY: this thread's window, forgotten above.
         unsafe { DestroyWindow(window) };
      }
   });
}

impl Ui {
   fn handle(&self) -> Handle {
      self.window.get().unwrap_or(null_mut())
   }

   /// `size` at this window's scale.
   const fn px(&self, size: i32) -> i32 {
      (size * self.dpi.get() + 48) / 96
   }

   /// Opens the window, hidden, unless it is already there.
   fn open(&self) -> bool {
      if self.window.get().is_some() {
         return true;
      }
      // SAFETY: a null name asks for this program.
      let instance = unsafe { GetModuleHandleW(null()) };
      let name = wide(CLASS);
      // SAFETY: resource 1 is the icon and 32512 the arrow every PC has. The
      // brush is kept until the end.
      let class = unsafe {
         let icon = LoadIconW(instance, 1);
         Class {
            size:       size_of::<Class>().try_into().unwrap_or(0),
            style:      0,
            procedure,
            extra:      0,
            window:     0,
            instance,
            icon,
            cursor:     LoadCursorW(null_mut(), 32512),
            background: CreateSolidBrush(color::BACK),
            menu:       null(),
            name:       name.as_ptr(),
            small_icon: icon,
         }
      };
      // SAFETY: the class and names outlive the calls. Registering again only
      // fails.
      let window = unsafe {
         RegisterClassExW(&raw const class);
         CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Pandacord").as_ptr(),
            STYLE,
            // `CW_USEDEFAULT`.
            i32::MIN,
            i32::MIN,
            size::WIDTH,
            400,
            null_mut(),
            null_mut(),
            instance,
            null(),
         )
      };
      if window.is_null() {
         return false;
      }
      self.window.set(Some(window));
      // `WM_CHANGEUISTATE`: no ring around the button in focus until the user
      // reaches for the keyboard.
      // SAFETY: this thread's window.
      unsafe { SendMessageW(window, 0x127, 0x1_0001, 0) };
      let mut token = 0;
      let input = PlusInput {
         version:   1,
         debug:     null(),
         no_thread: 0,
         no_codecs: 0,
      };
      // SAFETY: GDI+ stays up until the launcher exits.
      unsafe { GdiplusStartup(&raw mut token, &raw const input, null_mut()) };
      self.icon.set(icon(instance));
      // `DWMWA_USE_IMMERSIVE_DARK_MODE`, then Windows 11's title bar color. A
      // Windows without one of them refuses it and keeps its own.
      for (attribute, value) in [(20, 1), (35, color::BACK)] {
         // SAFETY: a 4-byte attribute of this thread's window.
         unsafe { DwmSetWindowAttribute(window, attribute, &raw const value, 4) };
      }
      // SAFETY: the screen's own context, released once.
      let dpi = unsafe {
         let dc = GetDC(window);
         let dpi = GetDeviceCaps(dc, 88);
         ReleaseDC(window, dc);
         dpi
      };
      self.scale(dpi_of(window).unwrap_or(dpi));
      true
   }

   /// Takes on `dpi` dots per inch.
   fn scale(&self, dpi: i32) {
      self.dpi.set(dpi.max(96));
      let font = |size: i32, weight: i32| {
         let face = wide("Segoe UI");
         // SAFETY: a NUL-terminated face name; ClearType, any character set.
         unsafe {
            CreateFontW(
               -self.px(size),
               0,
               0,
               0,
               weight,
               0,
               0,
               0,
               1,
               0,
               0,
               5,
               0,
               face.as_ptr(),
            )
         }
      };
      let old = self.fonts.replace(Fonts {
         title:  font(21, 600),
         text:   font(14, 400),
         strong: font(14, 600),
         note:   font(13, 400),
      });
      for font in [old.title, old.text, old.strong, old.note] {
         // SAFETY: made above for the scale before. Null is ignored.
         unsafe { DeleteObject(font) };
      }
   }

   /// The height `text` takes in `font` when wrapped to `width`, and the width
   /// of its longest line.
   fn measure(&self, text: &str, font: Handle, width: i32) -> (i32, i32) {
      let mut area = Rect::new(0, 0, width, 0);
      let text = wide(text);
      // SAFETY: the window's own context, given back as it was, and a
      // NUL-terminated text.
      unsafe {
         let dc = GetDC(self.handle());
         let before = SelectObject(dc, font);
         DrawTextW(dc, text.as_ptr(), -1, &raw mut area, DT_WRAP | DT_MEASURE);
         SelectObject(dc, before);
         ReleaseDC(self.handle(), dc);
      }
      (area.height(), area.width())
   }

   /// The height of a row holding `label`.
   fn row_height(&self, label: &str) -> i32 {
      let width = self.px(size::WIDTH - 2 * size::EDGE - size::PAD - size::TAIL);
      let (title, note) = label.split_once('\n').unwrap_or((label, ""));
      let fonts = self.fonts.get();
      let mut height = self.measure(title, fonts.strong, width).0;
      if !note.is_empty() {
         height += self.px(2) + self.measure(note, fonts.note, width).0;
      }
      height + self.px(24)
   }

   /// Replaces what the window shows with `page`, with room for a progress bar
   /// when it has one, and fits the window to it.
   fn lay_out(&self, page: &Page, bar: bool) {
      let window = self.handle();
      let old = self.controls.take();
      self.hot.set(None);
      for control in old {
         // SAFETY: a control this made.
         unsafe { DestroyWindow(control.window) };
      }
      let fonts = self.fonts.get();
      let px = |size| self.px(size);
      let inner = px(size::WIDTH - 2 * size::EDGE);
      let mut made = Vec::new();
      let mut top = px(size::EDGE);

      let left = px(size::EDGE + size::ICON + size::GAP);
      let room = px(size::WIDTH - size::EDGE) - left;
      let title = self.measure(&page.title, fonts.title, room).0;
      let icon = px(size::ICON);
      let area = Rect::new(left, top + (icon - title).max(0) / 2, room, title);
      made.push(self.text(&page.title, fonts.title, color::TEXT, area));
      top += title.max(icon) + px(size::GAP);
      if !page.text.is_empty() || bar {
         // A progress line changes as it goes, so it always has one line.
         let height = self.measure(&page.text, fonts.text, inner).0;
         let area = Rect::new(px(size::EDGE), top, inner, height);
         made.push(self.text(&page.text, fonts.text, color::MUTED, area));
         top += height + px(size::GAP);
      }
      self.bar.set(bar.then(|| (Rect::new(px(size::EDGE), top, inner, px(6)), 0)));
      if bar {
         top += px(6) + px(size::GAP);
      }

      let is_row = |look| matches!(look, Look::Row | Look::Switch(_));
      let mut footer = Vec::new();
      for (index, item) in page.items.iter().enumerate() {
         let near = |at: Option<usize>| {
            at.and_then(|at| page.items.get(at))
               .is_some_and(|item| is_row(item.look))
         };
         let (first, last) = (!near(index.checked_sub(1)), !near(Some(index + 1)));
         let height = match item.look {
            Look::Hero => px(size::HERO),
            Look::Row | Look::Switch(_) => self.row_height(&item.label),
            _ => {
               footer.push((index, item));
               continue;
            },
         };
         let area = Rect::new(px(size::EDGE), top, inner, height);
         made.push(self.button(index, item, area, first, last));
         top += height;
         if !is_row(item.look) || last {
            top += px(size::GAP);
         }
      }
      if !footer.is_empty() {
         let mut right = px(size::WIDTH - size::EDGE);
         let height = px(size::BUTTON);
         for (index, item) in footer {
            let width = self.measure(&item.label, fonts.strong, inner).1 + px(36);
            let left = if item.look == Look::Danger {
               // Its text lines up with the page's edge.
               px(size::EDGE - 18)
            } else {
               right -= width;
               right
            };
            let area = Rect::new(left, top, width, height);
            made.push(self.button(index, item, area, true, true));
            if item.look != Look::Danger {
               right -= px(8);
            }
         }
         top += height + px(size::GAP);
      }
      let height = top + px(size::EDGE - size::GAP);

      let focus = made
         .iter()
         .find(|control| control.look.is_some())
         .map(|control| control.window);
      self.controls.replace(made);
      self.fit(px(size::WIDTH), height);
      // SAFETY: this thread's window and one of its controls.
      unsafe {
         InvalidateRect(window, null(), 1);
         if IsWindowVisible(window) == 0 {
            // `SW_SHOWNORMAL`.
            ShowWindow(window, 1);
            SetForegroundWindow(window);
         }
         SetFocus(focus.unwrap_or(window));
      }
   }

   /// Sizes the window around `width` by `height`, keeping its middle where it
   /// is, or in the middle of the screen the first time.
   fn fit(&self, width: i32, height: i32) {
      let window = self.handle();
      let mut frame = Rect::new(0, 0, width, height);
      let mut now = Rect::default();
      let mut screen = Monitor {
         size:  size_of::<Monitor>().try_into().unwrap_or(0),
         whole: Rect::default(),
         work:  Rect::default(),
         flags: 0,
      };
      // SAFETY: every structure outlives its call and has its size set.
      let shown = unsafe {
         AdjustWindowRectEx(&raw mut frame, STYLE, 0, 0);
         GetWindowRect(window, &raw mut now);
         GetMonitorInfoW(MonitorFromWindow(window, 2), &raw mut screen);
         IsWindowVisible(window) != 0
      };
      let around = if shown { now } else { screen.work };
      let (width, height) = (frame.width(), frame.height());
      let work = screen.work;
      let left = i32::midpoint(around.left, around.right) - width / 2;
      let top = i32::midpoint(around.top, around.bottom) - height / 2;
      let left = left.min(work.right - width).max(work.left);
      let top = top.min(work.bottom - height).max(work.top);
      // `SWP_NOZORDER | SWP_NOACTIVATE`.
      // SAFETY: this thread's window.
      unsafe { SetWindowPos(window, null_mut(), left, top, width, height, 0x14) };
   }

   fn text(&self, text: &str, font: Handle, color: u32, area: Rect) -> Control {
      // `SS_NOPREFIX | SS_EDITCONTROL`, to wrap as `measure` does.
      let window = self.child("STATIC", text, 0x2080, 0, font, area);
      Control {
         window,
         look: None,
         label: String::new(),
         color,
         first: false,
         last: false,
      }
   }

   fn button(&self, index: usize, item: &Item, area: Rect, first: bool, last: bool) -> Control {
      const WNDPROC: i32 = -4;
      let id = FIRST + i32::try_from(index).unwrap_or(0);
      // What a screen reader says, which can't see the switch.
      let name = match item.look {
         Look::Switch(on) => {
            format!("{}\n{}", if on { "On" } else { "Off" }, item.label)
         },
         _ => item.label.clone(),
      };
      // `WS_TABSTOP | BS_OWNERDRAW`.
      let window = self.child(
         "BUTTON",
         &name.replace('\n', ". "),
         0x1_0000 | 0xB,
         id,
         self.fonts.get().strong,
         area,
      );
      // SAFETY: `button` has a window procedure's signature and passes on what
      // it doesn't handle.
      let before = unsafe {
         SetWindowLongPtrW(window, WNDPROC, (button as *const ()).addr().cast_signed())
      };
      self.buttons.set(before.cast_unsigned());
      Control {
         window,
         look: Some(item.look),
         label: item.label.clone(),
         color: 0,
         first,
         last,
      }
   }

   fn child(
      &self,
      class: &str,
      text: &str,
      style: u32,
      id: i32,
      font: Handle,
      area: Rect,
   ) -> Handle {
      const WM_SETFONT: u32 = 0x30;
      // `WS_CHILD | WS_VISIBLE`.
      // SAFETY: a system class and NUL-terminated strings, in this thread's
      // window. The font outlives the control.
      unsafe {
         let window = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            0x5000_0000 | style,
            area.left,
            area.top,
            area.width(),
            area.height(),
            self.handle(),
            std::ptr::without_provenance_mut(id.cast_unsigned() as usize),
            null_mut(),
            null(),
         );
         SendMessageW(window, WM_SETFONT, font.addr(), 0);
         window
      }
   }

   /// Runs the window until the user picks something or `tick`, called on every
   /// timer, sets a choice. `again` lays the page out anew when the window moves
   /// to a screen with another scale.
   fn wait(&self, mut tick: impl FnMut(&Self), again: impl Fn()) -> Choice {
      const WM_KEYDOWN: u32 = 0x100;
      const WM_TIMER: u32 = 0x113;
      const BM_CLICK: u32 = 0xF5;
      const RETURN: usize = 0x0D;
      const ESCAPE: usize = 0x1B;
      loop {
         if let Some(choice) = self.choice.take() {
            return choice;
         }
         let mut message = std::mem::MaybeUninit::<Message>::zeroed();
         // SAFETY: `message` is a writable `MSG`, whose zeroes are valid.
         let (got, message) = unsafe {
            let got = GetMessageW(message.as_mut_ptr(), null_mut(), 0, 0);
            (got, message.assume_init())
         };
         if got <= 0 {
            return Choice::Closed;
         }
         if message.id == WM_TIMER && message.window == self.handle() {
            tick(self);
         } else if message.id == WM_KEYDOWN && message.wparam == ESCAPE {
            self.choice.set(Some(Choice::Closed));
         } else if message.id == WM_KEYDOWN && message.wparam == RETURN {
            // SAFETY: the focused control, which is one of this window's
            // buttons. Enter would otherwise look for a default one.
            unsafe { SendMessageW(GetFocus(), BM_CLICK, 0, 0) };
         } else {
            // SAFETY: the message just read.
            unsafe {
               if IsDialogMessageW(self.handle(), &raw const message) == 0 {
                  TranslateMessage(&raw const message);
                  DispatchMessageW(&raw const message);
               }
            }
         }
         if self.rescaled.take() {
            again();
         }
      }
   }

   fn control(&self, window: Handle) -> Option<Control> {
      self
         .controls
         .borrow()
         .iter()
         .find(|control| control.window == window)
         .cloned()
   }

   /// Draws the window's own part: the icon and the progress bar.
   fn paint(&self, dc: Handle, area: Rect) {
      let Some(canvas) = Canvas::new(dc, area, color::BACK) else {
         return;
      };
      let (edge, size) = (self.px(size::EDGE), self.px(size::ICON));
      if let Some(icon) = self.icon.get() {
         let width = float(size);
         // SAFETY: a live image and drawing surface.
         unsafe {
            GdipDrawImageRect(canvas.graphics, icon, float(edge), float(edge), width, width);
         }
      }
      if let Some((bar, done)) = self.bar.get() {
         let round = float(bar.height()) / 2.0;
         canvas.fill(bar, [round; 4], color::LINE);
         let whole = bar.width();
         let part = if done == 0 {
            // Nothing to measure yet, so a piece of it goes back and forth.
            let piece = whole / 4;
            // SAFETY: no preconditions.
            let tick = unsafe { GetTickCount() } % 2400;
            let along = i32::try_from(tick.min(2400 - tick)).unwrap_or(0);
            Rect::new(bar.left + (whole - piece) * along / 1200, bar.top, piece, bar.height())
         } else {
            let done = i32::try_from(done.min(1000)).unwrap_or(0);
            Rect::new(
               bar.left,
               bar.top,
               (whole * done / 1000).max(bar.height()),
               bar.height(),
            )
         };
         canvas.fill(part, [round; 4], color::GREEN);
      }
   }

   fn draw(&self, item: &DrawItem) {
      const PRESSED: u32 = 0x1;
      const FOCUSED: u32 = 0x10;
      const NO_FOCUS_RING: u32 = 0x200;
      let Some(control) = self.control(item.window) else {
         return;
      };
      let Some(look) = control.look else {
         return;
      };
      let Some(canvas) = Canvas::new(item.dc, item.area, color::BACK) else {
         return;
      };
      let area = item.area;
      let pressed = item.state & PRESSED != 0;
      let hot = self.hot.get() == Some(item.window);
      let pick = |rest, over, down| {
         if pressed {
            down
         } else if hot {
            over
         } else {
            rest
         }
      };
      let fonts = self.fonts.get();
      let round = float(self.px(size::RADIUS));
      let small = float(self.px(8));
      let (top, bottom) = (
         if control.first { round } else { 0.0 },
         if control.last { round } else { 0.0 },
      );
      let corners = match look {
         Look::Row | Look::Switch(_) => [top, top, bottom, bottom],
         Look::Hero => [round; 4],
         _ => [small; 4],
      };
      match look {
         Look::Hero | Look::Main => {
            canvas.fill(
               area,
               corners,
               pick(color::GREEN, color::GREEN_HOVER, color::GREEN_PRESSED),
            );
            canvas.line(&control.label, fonts.strong, color::ON_GREEN, area);
         },
         Look::Plain => {
            canvas.fill(area, corners, pick(color::CARD, color::HOVER, color::PRESSED));
            canvas.line(&control.label, fonts.strong, color::TEXT, area);
         },
         Look::Danger => {
            canvas.fill(area, corners, pick(color::BACK, color::CARD, color::PRESSED));
            canvas.line(&control.label, fonts.strong, color::RED, area);
         },
         Look::Row | Look::Switch(_) => {
            canvas.fill(area, corners, pick(color::CARD, color::HOVER, color::PRESSED));
            if !control.first {
               let line = Rect::new(self.px(size::PAD), 0, area.right - self.px(size::PAD), 1);
               canvas.fill(line, [0.0; 4], color::LINE);
            }
            self.draw_row(&canvas, &control.label, look, area, hot);
         },
      }
      if item.state & FOCUSED != 0 && item.state & NO_FOCUS_RING == 0 {
         let ring = if matches!(look, Look::Hero | Look::Main) {
            color::ON_GREEN
         } else {
            color::GREEN
         };
         canvas.ring(area, corners, ring, float(self.px(2)));
      }
   }

   fn draw_row(&self, canvas: &Canvas, label: &str, look: Look, area: Rect, hot: bool) {
      let fonts = self.fonts.get();
      let (title, note) = label.split_once('\n').unwrap_or((label, ""));
      let left = self.px(size::PAD);
      let width = area.width() - left - self.px(size::TAIL);
      let height = self.measure(title, fonts.strong, width).0;
      let mut place = Rect::new(left, self.px(12), width, height);
      canvas.wrapped(title, fonts.strong, color::TEXT, place);
      if !note.is_empty() {
         place.top = place.bottom + self.px(2);
         place.bottom = area.bottom;
         canvas.wrapped(note, fonts.note, color::MUTED, place);
      }
      let middle = area.height() / 2;
      if let Look::Switch(on) = look {
         let (wide, tall) = (self.px(40), self.px(22));
         let track = Rect::new(area.right - left - wide, middle - tall / 2, wide, tall);
         let round = float(tall) / 2.0;
         let gap = self.px(4);
         let knob = tall - 2 * gap;
         let at = if on { track.right - gap - knob } else { track.left + gap };
         canvas.fill(track, [round; 4], if on { color::GREEN } else { color::LINE });
         canvas.fill(
            Rect::new(at, track.top + gap, knob, knob),
            [float(knob) / 2.0; 4],
            if on { color::ON_GREEN } else { color::KNOB_OFF },
         );
      } else {
         let (reach, right) = (self.px(4), area.right - left - self.px(6));
         let color = if hot { color::TEXT } else { color::MUTED };
         canvas.arrow(right, middle, reach, color, float(self.px(3)) / 2.0);
      }
   }
}

/// A picture of one control or the window, put on the screen whole once it is
/// done, so nothing flickers.
struct Canvas {
   screen:   Handle,
   area:     Rect,
   dc:       Handle,
   bitmap:   Handle,
   before:   Handle,
   graphics: Handle,
}

impl Canvas {
   fn new(screen: Handle, area: Rect, back: u32) -> Option<Self> {
      let mut graphics = null_mut();
      // SAFETY: `screen` is the context Windows gave to draw `area` in. What
      // is made here is undone by `drop`, or below when GDI+ refuses.
      unsafe {
         let dc = CreateCompatibleDC(screen);
         let bitmap = CreateCompatibleBitmap(screen, area.width(), area.height());
         let before = SelectObject(dc, bitmap);
         let brush = CreateSolidBrush(back);
         FillRect(dc, &raw const area, brush);
         DeleteObject(brush);
         SetBkMode(dc, 1);
         if GdipCreateFromHDC(dc, &raw mut graphics) != 0 {
            SelectObject(dc, before);
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
         }
         // Smooth edges, pixels counted from their corners, and the best
         // scaling for the icon.
         GdipSetSmoothingMode(graphics, 4);
         GdipSetPixelOffsetMode(graphics, 4);
         GdipSetInterpolationMode(graphics, 7);
         Some(Self {
            screen,
            area,
            dc,
            bitmap,
            before,
            graphics,
         })
      }
   }

   /// The outline of `area` moved in by `inset`, with `corners` rounded from
   /// the top left clockwise.
   fn path(area: Rect, corners: [f32; 4], inset: f32) -> Handle {
      let (left, top) = (float(area.left) + inset, float(area.top) + inset);
      let (right, bottom) = (float(area.right) - inset, float(area.bottom) - inset);
      let mut path = null_mut();
      // SAFETY: a new path, which the caller deletes. GDI+ refuses an arc with
      // no size, so a square corner is one too small to see.
      unsafe {
         GdipCreatePath(0, &raw mut path);
         let wide = corners.map(|corner| ((corner - inset) * 2.0).max(0.01));
         GdipAddPathArc(path, left, top, wide[0], wide[0], 180.0, 90.0);
         GdipAddPathArc(path, right - wide[1], top, wide[1], wide[1], 270.0, 90.0);
         GdipAddPathArc(path, right - wide[2], bottom - wide[2], wide[2], wide[2], 0.0, 90.0);
         GdipAddPathArc(path, left, bottom - wide[3], wide[3], wide[3], 90.0, 90.0);
         GdipClosePathFigure(path);
      }
      path
   }

   fn fill(&self, area: Rect, corners: [f32; 4], color: u32) {
      let path = Self::path(area, corners, 0.0);
      let mut brush = null_mut();
      // SAFETY: a live surface and path; what is made here is deleted here.
      unsafe {
         GdipCreateSolidFill(color::argb(color), &raw mut brush);
         GdipFillPath(self.graphics, brush, path);
         GdipDeleteBrush(brush);
         GdipDeletePath(path);
      }
   }

   fn ring(&self, area: Rect, corners: [f32; 4], color: u32, width: f32) {
      let path = Self::path(area, corners, width);
      let mut pen = null_mut();
      // SAFETY: as in `fill`.
      unsafe {
         GdipCreatePen1(color::argb(color), width, 2, &raw mut pen);
         GdipDrawPath(self.graphics, pen, path);
         GdipDeletePen(pen);
         GdipDeletePath(path);
      }
   }

   /// An arrow pointing right, its tip at `right` and `middle`.
   fn arrow(&self, right: i32, middle: i32, reach: i32, color: u32, width: f32) {
      let mut pen = null_mut();
      let (tip, middle, reach) = (float(right), float(middle), float(reach));
      // SAFETY: as in `fill`.
      unsafe {
         GdipCreatePen1(color::argb(color), width, 2, &raw mut pen);
         GdipSetPenStartCap(pen, 2);
         GdipSetPenEndCap(pen, 2);
         for way in [-reach, reach] {
            GdipDrawLine(self.graphics, pen, tip - reach, middle + way, tip, middle);
         }
         GdipDeletePen(pen);
      }
   }

   /// `text` on one line in the middle of `area`.
   fn line(&self, text: &str, font: Handle, color: u32, area: Rect) {
      self.write(text, font, color, area, DT_LINE | DT_CENTER);
   }

   fn wrapped(&self, text: &str, font: Handle, color: u32, area: Rect) {
      self.write(text, font, color, area, DT_WRAP);
   }

   fn write(&self, text: &str, font: Handle, color: u32, mut area: Rect, format: u32) {
      let text = wide(text);
      // SAFETY: this picture's context, given its font back, and a
      // NUL-terminated text.
      unsafe {
         let before = SelectObject(self.dc, font);
         SetTextColor(self.dc, color);
         DrawTextW(self.dc, text.as_ptr(), -1, &raw mut area, format);
         SelectObject(self.dc, before);
      }
   }
}

impl Drop for Canvas {
   fn drop(&mut self) {
      const SRCCOPY: u32 = 0x00CC_0020;
      let area = self.area;
      // SAFETY: made by `new`, each undone once, after GDI+ lets go of it.
      unsafe {
         GdipDeleteGraphics(self.graphics);
         BitBlt(
            self.screen,
            area.left,
            area.top,
            area.width(),
            area.height(),
            self.dc,
            0,
            0,
            SRCCOPY,
         );
         SelectObject(self.dc, self.before);
         DeleteObject(self.bitmap);
         DeleteDC(self.dc);
      }
   }
}

unsafe extern "system" fn procedure(
   window: Handle,
   id: u32,
   wparam: usize,
   lparam: isize,
) -> isize {
   const WM_PAINT: u32 = 0x0F;
   const WM_CLOSE: u32 = 0x10;
   const WM_ERASEBKGND: u32 = 0x14;
   const WM_DRAWITEM: u32 = 0x2B;
   const WM_COMMAND: u32 = 0x111;
   const WM_CTLCOLORSTATIC: u32 = 0x138;
   const WM_DPICHANGED: u32 = 0x2E0;

   let handled = UI.try_with(|ui| match id {
      WM_PAINT => {
         let mut paint = std::mem::MaybeUninit::<Paint>::zeroed();
         let mut area = Rect::default();
         // SAFETY: this window, inside its own paint message.
         unsafe {
            let dc = BeginPaint(window, paint.as_mut_ptr());
            GetClientRect(window, &raw mut area);
            ui.paint(dc, area);
            EndPaint(window, paint.as_ptr());
         }
         Some(0)
      },
      // `paint` covers everything.
      WM_ERASEBKGND => Some(1),
      WM_CLOSE => {
         ui.choice.set(Some(Choice::Closed));
         Some(0)
      },
      WM_COMMAND => {
         let item = i32::try_from(wparam & 0xFFFF).unwrap_or(0) - FIRST;
         // The high half is 0 for a click.
         if let Ok(item) = usize::try_from(item)
            && wparam >> 16 == 0
         {
            ui.choice.set(Some(Choice::Picked(item)));
         }
         Some(0)
      },
      WM_DRAWITEM => {
         // SAFETY: what Windows passes with this message, for its length.
         ui.draw(unsafe { &*(lparam as *const DrawItem) });
         Some(1)
      },
      WM_CTLCOLORSTATIC => {
         static BRUSH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
         let color = ui
            .control(std::ptr::without_provenance_mut(lparam.cast_unsigned()))
            .map_or(color::TEXT, |control| control.color);
         let dc = std::ptr::without_provenance_mut(wparam);
         // SAFETY: the control's context. The brush is kept until the end.
         unsafe {
            SetTextColor(dc, color);
            SetBkColor(dc, color::BACK);
            Some(
               BRUSH
                  .get_or_init(|| CreateSolidBrush(color::BACK).addr())
                  .cast_signed(),
            )
         }
      },
      WM_DPICHANGED => {
         ui.scale(i32::try_from(wparam & 0xFFFF).unwrap_or(96));
         ui.rescaled.set(true);
         Some(0)
      },
      _ => None,
   });
   match handled {
      Ok(Some(result)) => result,
      // SAFETY: the message as it came.
      _ => unsafe { DefWindowProcW(window, id, wparam, lparam) },
   }
}

/// Follows the mouse over a button, which Windows' own don't tell.
unsafe extern "system" fn button(window: Handle, id: u32, wparam: usize, lparam: isize) -> isize {
   const WM_MOUSEMOVE: u32 = 0x200;
   const WM_MOUSELEAVE: u32 = 0x2A3;
   const TME_LEAVE: u32 = 0x2;

   let before = UI.try_with(|ui| {
      let hot = ui.hot.get() == Some(window);
      if id == WM_MOUSEMOVE && !hot {
         ui.hot.set(Some(window));
         let mut track = TrackMouse {
            size: size_of::<TrackMouse>().try_into().unwrap_or(0),
            flags: TME_LEAVE,
            window,
            hover: 0,
         };
         // SAFETY: this button and a structure with its size set.
         unsafe {
            TrackMouseEvent(&raw mut track);
            InvalidateRect(window, null(), 0);
         }
      } else if id == WM_MOUSELEAVE && hot {
         ui.hot.set(None);
         // SAFETY: this button.
         unsafe { InvalidateRect(window, null(), 0) };
      }
      ui.buttons.get()
   });
   match before {
      // SAFETY: the procedure Windows gave the button, and the message as it
      // came.
      Ok(before) if before != 0 => unsafe {
         CallWindowProcW(before, window, id, wparam, lparam)
      },
      // SAFETY: the message as it came.
      _ => unsafe { DefWindowProcW(window, id, wparam, lparam) },
   }
}

/// The scale of the screen `window` is on, where Windows can tell (Windows 10
/// 1607).
fn dpi_of(window: Handle) -> Option<i32> {
   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
   }
   // SAFETY: user32 is loaded, and both names are NUL-terminated.
   let get = unsafe {
      GetProcAddress(
         GetModuleHandleW(wide("user32.dll").as_ptr()),
         c"GetDpiForWindow".as_ptr().cast(),
      )
   };
   if get.is_null() {
      return None;
   }
   // SAFETY: `GetDpiForWindow`'s signature, and this thread's window.
   let dpi = unsafe {
      std::mem::transmute::<*mut c_void, unsafe extern "system" fn(Handle) -> u32>(get)(window)
   };
   i32::try_from(dpi).ok().filter(|&dpi| dpi != 0)
}

/// The largest picture of the launcher's icon, a PNG.
fn icon(instance: Handle) -> Option<Handle> {
   const RT_ICON: usize = 3;
   /// Its place in `pandacord.ico`, which the build script numbers images by.
   const LARGEST: usize = 8;
   let mut bitmap = null_mut();
   // SAFETY: a resource of this program stays mapped while it runs, and
   // `SHCreateMemStream` copies it.
   let failed = unsafe {
      let resource = FindResourceW(instance, LARGEST, RT_ICON);
      if resource.is_null() {
         return None;
      }
      let bytes = LockResource(LoadResource(instance, resource));
      let stream = SHCreateMemStream(bytes, SizeofResource(instance, resource));
      stream.is_null() || GdipCreateBitmapFromStream(stream, &raw mut bitmap) != 0
   };
   (!failed && !bitmap.is_null()).then_some(bitmap)
}

fn wide(text: &str) -> Vec<u16> {
   text.encode_utf16().chain([0]).collect()
}

#[expect(clippy::cast_precision_loss, reason = "screen sizes are far below 2^24")]
const fn float(value: i32) -> f32 {
   value as f32
}
