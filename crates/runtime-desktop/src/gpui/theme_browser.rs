//! The theme browser on the Themes tab: Ultracord's themes, read from the
//! index it publishes, each with an install button that imports the same file
//! "+ URL" would, after its checksum matches the one the index lists.

use std::sync::{
   Mutex,
   PoisonError,
   atomic::{
      AtomicBool,
      Ordering,
   },
};

use phoenix_themes::import::MAX_THEME_BYTES;
use serde::Deserialize;

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   RawDiv,
   W_FULL,
   matches_query,
   plugins::{
      card_line,
      card_text,
      frame,
      grid,
   },
   themes,
};
use crate::{
   gpui_theme,
   looks,
   modal::PageField,
};

const INDEX: &str = "https://assets.ultracord.dev/themes/index.json";

/// The index is a few hundred kilobytes (the shader code of the animated themes
/// is most of it), so a reply past this is not the index.
const MAX_INDEX_BYTES: usize = 4 << 20;

/// One theme of the index. Fields the index adds later are ignored.
#[derive(Clone, Deserialize)]
struct Entry {
   name:        String,
   #[serde(default)]
   title:       String,
   #[serde(default)]
   description: String,
   #[serde(default)]
   version:     String,
   #[serde(default)]
   author:      String,
   url:         String,
   #[serde(default)]
   tags:        Vec<String>,
   #[serde(default)]
   mode:        String,
   #[serde(default)]
   size:        u64,
   #[serde(default)]
   sha256:      String,
}

impl Entry {
   fn title(&self) -> &str {
      if self.title.is_empty() { &self.name } else { &self.title }
   }

   /// The file the theme is saved as, which `import` names after the link.
   fn file(&self) -> String {
      format!("{}.theme.css", self.name)
   }

   /// Larger than Pandacord accepts, which a few shader themes are.
   const fn too_large(&self) -> bool {
      self.size > MAX_THEME_BYTES as u64
   }
}

enum Listing {
   Idle,
   Loading,
   Ready(Vec<Entry>),
   Failed(String),
}

static LISTING: Mutex<Listing> = Mutex::new(Listing::Idle);

/// Whether the Themes tab shows the browser in place of the user's themes.
static OPEN: AtomicBool = AtomicBool::new(false);

pub(super) fn is_open() -> bool {
   OPEN.load(Ordering::Relaxed)
}

/// Switches between the browser and the user's themes, reading the index the
/// first time it opens and again after a failure.
pub(super) fn toggle() {
   let opened = !OPEN.fetch_xor(true, Ordering::Relaxed);
   let stale = matches!(
      *LISTING.lock().unwrap_or_else(PoisonError::into_inner),
      Listing::Idle | Listing::Failed(_)
   );
   if opened && stale {
      refresh();
   } else {
      crate::settings::refresh();
   }
}

/// Reads the index again, off the UI thread.
pub(super) fn refresh() {
   {
      let mut listing = LISTING.lock().unwrap_or_else(PoisonError::into_inner);
      if matches!(*listing, Listing::Loading) {
         return;
      }
      *listing = Listing::Loading;
   }
   crate::settings::refresh();
   std::thread::spawn(|| {
      let next = match read_index() {
         Ok(entries) => Listing::Ready(entries),
         Err(err) => {
            log::warn!("pandacord theme browser: {err}");
            Listing::Failed(err)
         },
      };
      *LISTING.lock().unwrap_or_else(PoisonError::into_inner) = next;
      crate::settings::refresh();
   });
}

fn read_index() -> Result<Vec<Entry>, String> {
   let bytes = themes::fetch_https(INDEX)?;
   if bytes.len() > MAX_INDEX_BYTES {
      return Err("Ultracord's theme list is larger than expected, so it was not read".to_owned());
   }
   parse_index(&bytes)
}

/// The themes `bytes` lists. An entry of the wrong shape costs only itself.
fn parse_index(bytes: &[u8]) -> Result<Vec<Entry>, String> {
   let entries = serde_json::from_slice::<Vec<serde_json::Value>>(bytes)
      .map_err(|err| format!("Reading Ultracord's theme list: {err}"))?;
   Ok(entries
      .into_iter()
      .filter_map(|entry| {
         serde_json::from_value(entry)
            .inspect_err(|err| log::warn!("pandacord theme browser: left out a theme: {err}"))
            .ok()
      })
      .collect())
}

/// Downloads and imports the listed theme `name`, then reports how it went on
/// the tab like any import.
pub(super) fn install(name: String) {
   std::thread::spawn(move || {
      let entry = match &*LISTING.lock().unwrap_or_else(PoisonError::into_inner) {
         Listing::Ready(entries) => entries.iter().find(|entry| entry.name == name).cloned(),
         Listing::Idle | Listing::Loading | Listing::Failed(_) => None,
      };
      let result = entry.map_or_else(
         || Err(format!("{name} is not in the list any more, so it was not imported")),
         |entry| install_entry(&entry),
      );
      themes::report(result);
   });
}

fn install_entry(entry: &Entry) -> Result<String, String> {
   if entry.too_large() {
      return Err(format!(
         "{} is {} KB, over the {} KB Pandacord accepts for a theme",
         entry.title(),
         entry.size.div_ceil(1024),
         MAX_THEME_BYTES / 1024
      ));
   }
   let (bytes, url) =
      fetch_current(entry, |entry| themes::fetch_https(&entry.url), || relist(&entry.name))?;
   themes::save(&url, &bytes)
}

/// `entry`'s file and its URL, through `get`.
///
/// The list is read once, so a theme updated since then no longer matches it.
/// On a mismatch `relist` reads the list again, and its entry counts when it
/// names another checksum to check.
fn fetch_current(
   entry: &Entry,
   get: impl Fn(&Entry) -> Result<Vec<u8>, String>,
   relist: impl FnOnce() -> Option<Entry>,
) -> Result<(Vec<u8>, String), String> {
   let bytes = get(entry)?;
   let Err(err) = verify(&bytes, &entry.sha256) else {
      return Ok((bytes, entry.url.clone()));
   };
   let current = relist()
      .filter(|current| current.sha256 != entry.sha256)
      .ok_or(err)?;
   let bytes = get(&current)?;
   verify(&bytes, &current.sha256)?;
   Ok((bytes, current.url))
}

/// Reads the list again, for the tab too, and returns its theme `name`.
fn relist(name: &str) -> Option<Entry> {
   let entries = read_index()
      .inspect_err(|err| log::warn!("pandacord theme browser: {err}"))
      .ok()?;
   let found = entries.iter().find(|entry| entry.name == name).cloned();
   *LISTING.lock().unwrap_or_else(PoisonError::into_inner) = Listing::Ready(entries);
   crate::settings::refresh();
   found
}

/// Refuses a download that is not the file the index describes, so a changed or
/// swapped file is not imported.
#[cfg(any(windows, target_os = "linux"))]
fn verify(bytes: &[u8], expected: &str) -> Result<(), String> {
   use std::fmt::Write as _;

   use sha2::{
      Digest as _,
      Sha256,
   };

   if expected.is_empty() {
      return Err("Ultracord lists no checksum for this theme, so it was not imported".to_owned());
   }
   let digest = Sha256::digest(bytes)
      .iter()
      .fold(String::new(), |mut text, byte| {
         let _ = write!(text, "{byte:02x}");
         text
      });
   if digest.eq_ignore_ascii_case(expected) {
      Ok(())
   } else {
      Err("The download does not match the checksum Ultracord lists, so it was not imported".to_owned())
   }
}

/// macOS builds carry no SHA-256 here, so the HTTPS download is all there is.
#[cfg(not(any(windows, target_os = "linux")))]
fn verify(_: &[u8], _: &str) -> Result<(), String> {
   Ok(())
}

/// The search box and buttons, the state of the list, then a card per theme the
/// search matches.
pub(super) fn render(b: &Builder, root: RawDiv, search: Option<PageField>) -> RawDiv {
   let mut bar = b.card(10.0, 12.0, 10.0, 0.22);
   let mut query = String::new();
   if let Some(mut field) = search {
      let mut wrap = b.raw_div();
      b.style_div(&mut wrap, |s| s.length(s.at.size[0], W_FULL));
      if b.push_any(&mut wrap, &mut field.element) {
         bar = b.push_div(bar, wrap);
         query = field.text;
      }
   }

   let mut row = b.h_row(10.0, true);
   if let Some(about) = b.text_line(
      "Ultracord's themes. Install adds one to your themes, where you turn it on.",
      b.theme.muted,
      13.0,
   ) {
      row = b.push_div(row, about);
   }
   let mut actions = b.h_row(6.0, false);
   actions = b.push_button(
      actions,
      "pandacord-theme-browse-back",
      "My Themes",
      BtnVariant::Primary,
      BtnSize::Small,
      Action::ToggleThemeBrowser,
   );
   actions = b.push_button(
      actions,
      "pandacord-theme-browse-refresh",
      "Refresh",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::RefreshThemeBrowser,
   );
   row = b.push_div(row, actions);
   bar = b.push_div(bar, row);

   let state = match &*LISTING.lock().unwrap_or_else(PoisonError::into_inner) {
      Listing::Idle | Listing::Loading => Err(("Loading the list...".to_owned(), b.theme.muted)),
      Listing::Failed(err) => Err((err.clone(), b.theme.danger)),
      Listing::Ready(entries) => Ok(entries.clone()),
   };
   if let Some(notice) = themes::notice_line(b) {
      bar = b.push_div(bar, notice);
   }
   let entries = match state {
      Ok(entries) => entries,
      Err((text, color)) => {
         if let Some(line) = b.text_line(&text, color, 13.0) {
            bar = b.push_div(bar, line);
         }
         return b.push_div(root, bar);
      },
   };
   let root = b.push_div(root, bar);

   let have: Vec<String> = gpui_theme::list(&looks::themes_dir())
      .into_iter()
      .map(|theme| theme.file)
      .collect();
   let cards = entries
      .iter()
      .filter(|entry| {
         let more = format!(
            "{} {} {} {}",
            entry.description,
            entry.tags.join(" "),
            entry.author,
            entry.mode
         );
         matches_query(entry.title(), Some(&more), &query)
      })
      .map(|entry| card(b, entry, have.contains(&entry.file())))
      .collect();
   b.push_div(
      root,
      grid(b, "Ultracord themes", cards, "No themes match the search."),
   )
}

fn card(b: &Builder, entry: &Entry, installed: bool) -> RawDiv {
   let details: Vec<String> = [
      (!entry.author.is_empty()).then(|| format!("by {}", entry.author)),
      (!entry.version.is_empty()).then(|| format!("v{}", entry.version)),
      (!entry.mode.is_empty()).then(|| entry.mode.clone()),
   ]
   .into_iter()
   .flatten()
   .collect();
   let mut text = card_text(b, entry.title(), &entry.description, None);
   if !details.is_empty() {
      text = card_line(b, text, &details.join(" \u{b7} "));
   }

   let mut controls = b.h_row(8.0, false);
   if entry.too_large() {
      if let Some(chip) = b.chip("Too large to import", b.theme.danger, 0.16) {
         controls = b.push_div(controls, chip);
      }
   } else {
      controls = b.push_button(
         controls,
         &format!("pandacord-theme-get-{}", entry.name),
         if installed { "Reinstall" } else { "Install" },
         if installed { BtnVariant::Secondary } else { BtnVariant::Primary },
         BtnSize::Small,
         Action::InstallBrowsedTheme(entry.name.clone()),
      );
   }
   frame(b, text, controls)
}

#[cfg(test)]
mod tests {
   use super::*;

   const SAMPLE: &str = r#"[
      {"name": "synthwave", "title": "Synthwave", "description": "A neon grid.",
       "version": "1.0.1", "author": "Ultracord", "tags": ["retro", "animated"],
       "mode": "dark", "size": 4868, "colors": "{}", "shader": "{}", "extra": 1,
       "url": "https://assets.ultracord.dev/themes/synthwave.theme.css",
       "sha256": "ab"},
      {"name": "bare", "url": "https://assets.ultracord.dev/themes/bare.theme.css"}
   ]"#;

   #[test]
   fn reads_the_index_and_ignores_unknown_fields() {
      let entries: Vec<Entry> = serde_json::from_str(SAMPLE).unwrap();
      assert_eq!(entries.len(), 2);
      assert_eq!(entries[0].title(), "Synthwave");
      assert_eq!(entries[0].tags, ["retro", "animated"]);
      assert_eq!(entries[0].file(), "synthwave.theme.css");
   }

   #[test]
   fn an_entry_of_the_wrong_shape_leaves_the_others() {
      let body = br#"[{"name": "good", "url": "https://a.test/good.theme.css"}, {"name": "no-url"},
         {"name": "odd", "url": "https://a.test/odd.theme.css", "size": "big"}, 7]"#;
      let entries = parse_index(body).unwrap();
      assert_eq!(entries.len(), 1);
      assert_eq!(entries[0].name, "good");
      assert!(parse_index(b"<html>").is_err());
   }

   #[cfg(any(windows, target_os = "linux"))]
   #[test]
   fn a_theme_updated_since_the_list_was_read_still_installs() {
      let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
      let at = |sha256: &str| {
         Entry {
            sha256: sha256.to_owned(),
            ..parse_index(SAMPLE.as_bytes()).unwrap().remove(1)
         }
      };
      // The server has only the newest file.
      let get = |_: &Entry| Ok(b"abc".to_vec());
      let never = || -> Option<Entry> { panic!("read the list again for nothing") };
      assert!(fetch_current(&at(abc), get, never).is_ok());
      assert_eq!(fetch_current(&at("old"), get, || Some(at(abc))).unwrap().0, b"abc");
      // Nothing unchecked gets through.
      for listed in [Some(at("old")), Some(at("odd")), Some(at("")), None] {
         assert!(fetch_current(&at("old"), get, || listed).is_err());
      }
   }

   #[test]
   fn a_theme_without_a_title_is_named_by_its_file() {
      let entries: Vec<Entry> = serde_json::from_str(SAMPLE).unwrap();
      assert_eq!(entries[1].title(), "bare");
      assert_eq!(entries[1].sha256, "");
   }

   #[test]
   fn refuses_what_pandacord_cannot_import() {
      let mut entry: Vec<Entry> = serde_json::from_str(SAMPLE).unwrap();
      let mut entry = entry.remove(0);
      assert!(!entry.too_large());
      entry.size = MAX_THEME_BYTES as u64 + 1;
      assert!(entry.too_large());
      assert!(install_entry(&entry).unwrap_err().contains("over the 1024 KB"));
   }

   #[cfg(any(windows, target_os = "linux"))]
   #[test]
   fn checks_the_download_against_the_listed_checksum() {
      // SHA-256 of "abc".
      let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
      assert!(verify(b"abc", abc).is_ok());
      assert!(verify(b"abc", &abc.to_uppercase()).is_ok());
      assert!(verify(b"abd", abc).is_err());
      assert!(verify(b"abc", "").is_err());
   }
}
