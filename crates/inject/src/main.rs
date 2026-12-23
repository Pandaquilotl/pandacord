//! `pandacord.exe`, the Windows launcher, also `phoenix-inject [phoenix.dll] [--
//! discord args]`.
//!
//! `Discord.exe` resolves its imports from System32 only (`DependentLoadFlags`
//! 0x800), so a DLL planted beside it isn't loaded. This starts it
//! suspended and queues `LoadLibraryW(phoenix.dll)` as an APC on its main
//! thread, which runs once the OS loader finishes and before Discord's own
//! code. Quit Discord first: a second instance hands off to the running one
//! and exits.
//!
//! Without a DLL argument it installs itself to `%LOCALAPPDATA%\Pandacord` with
//! Start Menu and Desktop shortcuts, and fetches the site's newest
//! `phoenix.dll` there before each launch, replacing itself first when the
//! site ships a newer launcher. Discord's own files stay untouched, so its
//! updates never undo Pandacord, unless the user has Pandacord load inside
//! Discord however it is started (`inside.rs`). `--uninstall` undoes all of it.
//!
//! `--discord <dir>`, or `PANDACORD_DISCORD`, starts the Discord Phoenix in
//! `dir` (an install folder holding `app`, or the folder holding the
//! executable). Installing saves it in `discord.txt`, which later starts
//! follow. Without one saved, the launcher looks for Phoenix installs under
//! `%LOCALAPPDATA%` and asks which to use when it finds several.
//!
//! When it finds none, it offers to install Discord Phoenix into
//! `%LOCALAPPDATA%\DiscordPhoenix\app`, the official installer's folder: the
//! build the site's `discord.json` pins, or the newest on one of Discord's
//! channels. `--install-discord` offers the same and replaces the Discord
//! there, keeping its data, then exits without starting it.
//!
//! `--manage` opens the installer window, as Pandacord's entry in Windows'
//! installed apps does (`apps.rs`): what is installed, and links to start
//! Discord with or without plugins, install or replace Phoenix, load Pandacord
//! inside Discord, repair shortcuts, switch to the standard Discord, open the
//! plugins folder and uninstall.
//!
//! `--edit-discord <pid>`, which a running Pandacord starts when Discord's
//! updater brings a build, waits for that process to close and has the newest
//! build load Pandacord, when the user has that on.
//!
//! `--switch phoenix` closes a running standard Discord, after asking, and
//! starts Discord Phoenix with Pandacord. `--switch stock` closes Phoenix the
//! same way and starts the standard Discord. Neither installs, removes or
//! changes anything: each client keeps its own login and settings.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)] mod apps;
#[cfg(windows)] mod channel;
#[cfg(windows)] mod discord;
#[cfg(windows)] mod distro;
#[cfg(windows)] mod http;
#[cfg(windows)] mod install;
#[cfg(any(windows, test))] mod inside;
#[cfg(any(windows, test))] mod load_flags;
#[cfg(any(windows, test))] mod loaders;
#[cfg(any(windows, test))] mod manage;
#[cfg(windows)] mod shortcuts;
#[cfg(any(windows, test))] mod stock;
#[cfg(any(windows, test))] mod version_info;
#[cfg(windows)] mod window;

#[cfg(windows)]
fn main() {
   misstep::install_panic_hook();
   if let Err(err) = windows::run() {
      windows::alert(&windows::describe(&err));
      std::process::exit(1);
   }
}

#[cfg(not(windows))]
fn main() {
   eprintln!("phoenix-inject only runs on Windows");
}

#[cfg(windows)]
mod windows {
   use std::{
      env,
      ffi::{
         OsStr,
         OsString,
         c_void,
      },
      fs,
      io,
      os::windows::ffi::{
         OsStrExt,
         OsStringExt,
      },
      path::{
         Path,
         PathBuf,
      },
      process::Command,
      ptr,
      sync::atomic::{
         AtomicBool,
         Ordering,
      },
      thread,
      time::Duration,
   };

   use misstep::{
      OptionExt,
      ResultExt,
   };

   use crate::window::{
      Choice,
      Item,
      Look,
      Page,
   };

   type Handle = *mut c_void;

   #[repr(C)]
   struct ProcessInformation {
      process:    Handle,
      thread:     Handle,
      process_id: u32,
      thread_id:  u32,
   }

   const LAUNCHER_ASSET: &str = if cfg!(target_arch = "aarch64") {
      "pandacord-windows-aarch64.exe"
   } else {
      "pandacord-windows-x86_64.exe"
   };
   /// Pandacord's own site, which serves the runtime and launcher built from
   /// this tree (`scripts/publish-runtime.py`).
   /// `runtime::update::ASSETS` names the same place for the runtime.
   const SITE: &str = "https://pandaquilotl.github.io/pandacord-runtime";
   /// The environment variable that points the launcher at another site, such
   /// as a local one for testing.
   const SITE_VAR: &str = "PANDACORD_SITE";
   const LOADER_ASSET: &str = if cfg!(target_arch = "aarch64") {
      "phoenix-windows-aarch64.dll"
   } else {
      "phoenix-windows-x86_64.dll"
   };
   /// This loader's key in `version.json`'s `discord_loaders`.
   const PLATFORM: &str = if cfg!(target_arch = "aarch64") {
      "windows-aarch64"
   } else {
      "windows-x86_64"
   };

   /// `crates/version-dll`, which the site serves for `inside.rs`.
   const LIBRARY_ASSET: &str = if cfg!(target_arch = "aarch64") {
      "pandacord-version-aarch64.dll"
   } else {
      "pandacord-version-x86_64.dll"
   };

   const CREATE_SUSPENDED: u32 = 0x4;
   const MEM_COMMIT_RESERVE: u32 = 0x3000;
   const PAGE_READWRITE: u32 = 0x4;

   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn CreateProcessW(
         application: *const u16,
         command_line: *mut u16,
         process_attributes: *const c_void,
         thread_attributes: *const c_void,
         inherit_handles: i32,
         flags: u32,
         environment: *const c_void,
         directory: *const u16,
         startup: *const c_void,
         info: *mut ProcessInformation,
      ) -> i32;
      fn VirtualAllocEx(
         process: Handle,
         address: *const c_void,
         size: usize,
         kind: u32,
         protect: u32,
      ) -> *mut c_void;
      fn WriteProcessMemory(
         process: Handle,
         address: *mut c_void,
         buffer: *const c_void,
         size: usize,
         written: *mut usize,
      ) -> i32;
      fn GetModuleHandleW(name: *const u16) -> Handle;
      fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
      fn QueueUserAPC(function: *mut c_void, thread: Handle, data: usize) -> u32;
      fn ResumeThread(thread: Handle) -> u32;
      fn TerminateProcess(process: Handle, code: u32) -> i32;
      fn CloseHandle(handle: Handle) -> i32;
      fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
      fn Process32FirstW(snapshot: Handle, entry: *mut c_void) -> i32;
      fn Process32NextW(snapshot: Handle, entry: *mut c_void) -> i32;
      fn Module32FirstW(snapshot: Handle, entry: *mut c_void) -> i32;
      fn Module32NextW(snapshot: Handle, entry: *mut c_void) -> i32;
      fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
      fn QueryFullProcessImageNameW(
         process: Handle,
         flags: u32,
         name: *mut u16,
         size: *mut u32,
      ) -> i32;
      fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
   }

   #[link(name = "advapi32")]
   unsafe extern "system" {
      fn RegDeleteKeyValueW(key: isize, sub_key: *const u16, value: *const u16) -> i32;
   }

   #[link(name = "user32")]
   unsafe extern "system" {
      fn MessageBoxW(window: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
   }

   /// Where the site serves `version.json` and the loaders. `PANDACORD_SITE`
   /// points it elsewhere; either way it must be https or a localhost server,
   /// since what it serves is loaded into Discord.
   fn site() -> misstep::Result<String> {
      let site = env::var(SITE_VAR).unwrap_or_else(|_| SITE.to_owned());
      if !site_allowed(&site) {
         misstep::bail!("{SITE_VAR} must be https:// or a localhost server, not {site}");
      }
      Ok(site.trim_end_matches('/').to_owned())
   }

   fn site_allowed(site: &str) -> bool {
      site.starts_with("https://")
         || ["http://127.0.0.1", "http://localhost"]
            .iter()
            .any(|local| {
               site
                  .strip_prefix(local)
                  .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
            })
   }

   /// Tells the user what went wrong: `text`'s first paragraph, then the rest.
   pub fn alert(text: &str) {
      // `MB_ICONERROR`.
      notice(text, 0x10);
   }

   /// Tells the user good news.
   fn inform(text: &str) {
      // `MB_ICONINFORMATION`.
      notice(text, 0x40);
   }

   fn notice(text: &str, icon: u32) {
      if crate::window::show(&page(text, vec![Item::new(Look::Main, "OK")])) == Choice::NoWindow {
         message_box(text, icon);
      }
   }

   /// A page saying `text`, its first paragraph the title.
   fn page(text: &str, items: Vec<Item>) -> Page {
      let (title, text) = text.split_once("\n\n").unwrap_or((text, ""));
      Page {
         title: title.to_owned(),
         text: text.to_owned(),
         items,
      }
   }

   /// Windows' own box, for when it gives no window to draw in.
   fn message_box(text: &str, kind: u32) -> i32 {
      // SAFETY: both strings are NUL-terminated and outlive the call.
      unsafe {
         MessageBoxW(
            ptr::null_mut(),
            wide(text).as_ptr(),
            wide("Pandacord").as_ptr(),
            kind,
         )
      }
   }

   /// `err` for a person: its outermost context, a sentence saying what
   /// happened and what to do, then the rest as details for a bug report.
   pub fn describe(err: &misstep::Report) -> String {
      let mut contexts = err.contexts().iter().rev();
      let Some(headline) = contexts.next() else {
         return err.to_string();
      };
      let details = contexts
         .map(ToString::to_string)
         .chain(err.chain().map(ToString::to_string))
         .collect::<Vec<_>>()
         .join(": ");
      format!("{headline}\n\nDetails: {details}")
   }

   /// Asks a yes or no question, true for yes, which `yes` names.
   fn ask(text: &str, yes: &str) -> bool {
      let items = vec![Item::new(Look::Main, yes), Item::new(Look::Plain, "Not now")];
      match crate::window::show(&page(text, items)) {
         Choice::Picked(index) => index == 0,
         Choice::Closed => false,
         // `MB_YESNO | MB_ICONQUESTION`, and `IDYES`.
         Choice::NoWindow => message_box(text, 0x24) == 6,
      }
   }

   const SNAPSHOT_PROCESSES: u32 = 0x2;
   const SNAPSHOT_MODULES: u32 = 0x8 | 0x10;
   /// `TERMINATE | QUERY_LIMITED_INFORMATION | SYNCHRONIZE`.
   const PROCESS_ACCESS: u32 = 0x0010_1001;

   /// The UTF-16 text in `entry` from byte `at`, up to its NUL.
   fn entry_text(entry: &[u8], at: usize) -> OsString {
      let units: Vec<u16> = entry[at..]
         .as_chunks::<2>()
         .0
         .iter()
         .map(|pair| u16::from_le_bytes(*pair))
         .take_while(|&unit| unit != 0)
         .collect();
      OsString::from_wide(&units)
   }

   /// Every running process of `exe`, opened to end it: Discord's main
   /// process and its helpers. In a channel install that includes an older
   /// build still running, which a second start would hand off to.
   fn running(exe: &Path) -> Vec<(Handle, u32)> {
      let name = exe.file_name().unwrap_or_default();
      let want = exe.as_os_str().to_string_lossy().to_lowercase();
      let channel = |exe: &Path| {
         let root = crate::channel::root(exe.parent()?)?;
         Some(root.as_os_str().to_string_lossy().to_lowercase())
      };
      let want_channel = channel(exe);
      // SAFETY: a process snapshot of the whole system.
      let snapshot = unsafe { CreateToolhelp32Snapshot(SNAPSHOT_PROCESSES, 0) };
      if snapshot as isize == -1 {
         return Vec::new();
      }
      // `PROCESSENTRY32W`: its size first, the pid at 8, the file name at 44.
      let mut entry = [0u64; 71];
      entry[0] = 568;
      let mut found = Vec::new();
      // SAFETY: `entry` is a 568-byte `PROCESSENTRY32W` with its size set.
      let mut more = unsafe { Process32FirstW(snapshot, entry.as_mut_ptr().cast()) } != 0;
      while more {
         let bytes: &[u8] = as_bytes(&entry);
         let pid = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
         if entry_text(bytes, 44).eq_ignore_ascii_case(name) {
            // SAFETY: opens by pid, checked for null below.
            let process = unsafe { OpenProcess(PROCESS_ACCESS, 0, pid) };
            if !process.is_null() {
               let mut path = [0u16; 1024];
               let mut len = u32::try_from(path.len()).unwrap_or(1024);
               // SAFETY: `path` holds `len` units.
               let named = unsafe {
                  QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &raw mut len)
               } != 0;
               let path = String::from_utf16_lossy(&path[..len as usize]).to_lowercase();
               let same = path == want
                  || want_channel.is_some() && channel(Path::new(&path)) == want_channel;
               if named && same {
                  found.push((process, pid));
               } else {
                  // SAFETY: opened above, closed once.
                  unsafe { CloseHandle(process) };
               }
            }
         }
         // SAFETY: as above.
         more = unsafe { Process32NextW(snapshot, entry.as_mut_ptr().cast()) } != 0;
      }
      // SAFETY: the snapshot is closed once.
      unsafe { CloseHandle(snapshot) };
      found
   }

   /// Whether process `pid` has a module named `dll` loaded.
   fn has_module(pid: u32, dll: &OsStr) -> bool {
      // SAFETY: a module snapshot of one process.
      let snapshot = unsafe { CreateToolhelp32Snapshot(SNAPSHOT_MODULES, pid) };
      if snapshot as isize == -1 {
         return false;
      }
      // `MODULEENTRY32W`: its size first, the module name at 48.
      let mut entry = [0u64; 135];
      entry[0] = 1080;
      let mut found = false;
      // SAFETY: `entry` is a 1080-byte `MODULEENTRY32W` with its size set.
      let mut more = unsafe { Module32FirstW(snapshot, entry.as_mut_ptr().cast()) } != 0;
      while more && !found {
         found = entry_text(as_bytes(&entry), 48).eq_ignore_ascii_case(dll);
         // SAFETY: as above.
         more = unsafe { Module32NextW(snapshot, entry.as_mut_ptr().cast()) } != 0;
      }
      // SAFETY: the snapshot is closed once.
      unsafe { CloseHandle(snapshot) };
      found
   }

   const fn as_bytes(words: &[u64]) -> &[u8] {
      // SAFETY: any `u64`s are valid bytes, and the length covers them.
      unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), size_of_val(words)) }
   }

   fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
      text.as_ref().encode_wide().chain([0]).collect()
   }

   fn append_quoted(command: &mut Vec<u16>, arg: &OsStr) {
      const QUOTE: u16 = b'"' as u16;
      const SLASH: u16 = b'\\' as u16;
      command.push(QUOTE);
      let mut slashes = 0;
      for unit in arg.encode_wide() {
         if unit == SLASH {
            slashes += 1;
            continue;
         }
         // Windows treats backslashes before a quote as escapes.
         let count = if unit == QUOTE {
            slashes * 2 + 1
         } else {
            slashes
         };
         command.extend(std::iter::repeat_n(SLASH, count));
         command.push(unit);
         slashes = 0;
      }
      command.extend(std::iter::repeat_n(SLASH, slashes * 2));
      command.push(QUOTE);
   }

   fn check(ok: bool) -> io::Result<()> {
      if ok {
         Ok(())
      } else {
         Err(io::Error::last_os_error())
      }
   }

   /// `--wait-pid <pid>`, which an in-app restart passes so this starts
   /// Discord only once the old one is gone.
   fn wait_pid(
      args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
   ) -> misstep::Result<Option<u32>> {
      if args.next_if(|arg| arg == "--wait-pid").is_none() {
         return Ok(None);
      }
      let pid = args
         .next()
         .and_then(|pid| pid.to_str()?.parse::<u32>().ok())
         .context("--wait-pid needs a process id")?;
      Ok(Some(pid))
   }

   /// Waits up to `timeout`, or without end, for process `pid` to exit. One already gone, or
   /// one this can't open, doesn't wait.
   fn wait_for_exit(pid: u32, timeout: Option<Duration>) {
      const SYNCHRONIZE: u32 = 0x0010_0000;
      // SAFETY: opens by pid, checked for null below.
      let process = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
      if process.is_null() {
         return;
      }
      let millis = timeout.map_or(u32::MAX, |timeout| {
         u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX)
      });
      // SAFETY: opened with SYNCHRONIZE above, and closed once.
      unsafe {
         WaitForSingleObject(process, millis);
         CloseHandle(process);
      }
   }

   /// Tells `crates/version-dll` that this start loads Pandacord itself.
   const LAUNCHED: &str = "PANDACORD_LAUNCHED";
   /// Set for the launcher a self-update starts, so it doesn't update again.
   const SELF_UPDATED: &str = "PANDACORD_SELF_UPDATED";
   /// Picks the Discord install like `--discord`. Discord inherits it, so
   /// every restart through the launcher starts the same install.
   const DISCORD_VAR: &str = "PANDACORD_DISCORD";

   /// `--discord <dir>`, which comes before the other arguments.
   fn discord_arg(
      args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
   ) -> misstep::Result<Option<PathBuf>> {
      if args.next_if(|arg| arg == "--discord").is_none() {
         return Ok(None);
      }
      let dir = args
         .next()
         .filter(|dir| !dir.is_empty())
         .context("--discord needs the folder Discord Phoenix is installed in")?;
      Ok(Some(PathBuf::from(dir)))
   }

   /// The client `--switch` starts.
   #[derive(Clone, Copy, Debug, PartialEq, Eq)]
   enum Switch {
      Phoenix,
      Stock,
   }

   /// `--switch <phoenix|stock>`, which comes after `--discord`.
   fn switch_arg(
      args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
   ) -> misstep::Result<Option<Switch>> {
      if args.next_if(|arg| arg == "--switch").is_none() {
         return Ok(None);
      }
      let name = args.next().context("--switch needs phoenix or stock")?;
      match name.to_string_lossy().to_lowercase().as_str() {
         "phoenix" => Ok(Some(Switch::Phoenix)),
         "stock" => Ok(Some(Switch::Stock)),
         other => misstep::bail!("--switch takes phoenix or stock, not {other:?}"),
      }
   }

   /// Ends the processes `running` found, once the user agreed, and waits for
   /// them. Without `end` it only lets go of them.
   fn finish(open: Vec<(Handle, u32)>, end: bool) {
      for &(process, _) in &open {
         if end {
            // SAFETY: opened with TERMINATE by `running`.
            unsafe { TerminateProcess(process, 0) };
         }
      }
      for (process, _) in open {
         if end {
            // SAFETY: opened with SYNCHRONIZE by `running`.
            unsafe { WaitForSingleObject(process, 5000) };
         }
         // SAFETY: opened by `running`, closed once.
         unsafe { CloseHandle(process) };
      }
   }

   /// `--manage`: the installer window, shown again after each action until
   /// the user starts Discord, leaves, or uninstalls.
   fn manage(local: &Path, home: &Path) -> misstep::Result<Next> {
      use crate::manage::{
         Action,
         State,
      };
      loop {
         let app = saved_app(home)
            .or_else(|| crate::discord::installs(local).into_iter().next())
            .unwrap_or_else(|| default_app(local));
         let client = crate::discord::phoenix(&app);
         let phoenix_running = client.as_deref().is_some_and(is_running);
         let runtime = home.join("phoenix.dll").is_file().then(|| {
            fs::read_to_string(home.join("version.txt"))
               .map_or_else(|_| String::new(), |text| text.trim().to_owned())
         });
         let state = State {
            app: app.clone(),
            runtime,
            phoenix: client.as_deref().and_then(crate::discord::version),
            phoenix_running,
            inside: inside_state(home, &app, client.as_deref()),
            stock: crate::stock::find(local)
               .iter()
               .map(|stock| stock.label)
               .collect(),
         };
         let actions = state.actions();
         let items = actions
            .iter()
            .map(|(action, label)| {
               let look = match action {
                  Action::Start => Look::Hero,
                  Action::Inside(turn) => Look::Switch(!turn),
                  Action::Uninstall => Look::Danger,
                  _ => Look::Row,
               };
               Item::new(look, label)
            })
            .collect();
         let page = Page {
            title: "Pandacord".to_owned(),
            text: state.status(),
            items,
         };
         let action = match crate::window::show(&page) {
            Choice::Picked(index) => actions[index].0,
            Choice::Closed => return Ok(Next::Exit),
            Choice::NoWindow => {
               alert(&state.status());
               return Ok(Next::Exit);
            },
         };
         match action {
            Action::Start => return Ok(Next::Start { no_runtime: false }),
            Action::StartWithoutPlugins => return Ok(Next::Start { no_runtime: true }),
            Action::InstallDiscord => {
               if let Err(err) = reinstall_discord(local, home) {
                  alert(&describe(&err));
               }
            },
            Action::Inside(on) => {
               if let Err(err) = turn_inside(local, home, &app, on) {
                  alert(&describe(&err));
               }
            },
            Action::Repair => repair(home, &app),
            Action::SwitchToStock => {
               switch_to_stock(local)?;
               return Ok(Next::Exit);
            },
            Action::OpenData => {
               let data = crate::discord::data_dir(local, &app).join("pandacord");
               let _ = fs::create_dir_all(&data);
               let _ = Command::new("explorer.exe").arg(&data).spawn();
            },
            Action::Uninstall => {
               if ask(
                  &format!(
                     "Uninstall Pandacord?\n\nThis removes the launcher, the plugin runtime and the \
                      shortcuts in {}. Discord itself, and your plugins and settings, stay.",
                     home.display()
                  ),
                  "Uninstall",
               ) {
                  uninstall_from_outside(local, home)?;
                  return Ok(Next::Exit);
               }
            },
         }
      }
   }

   fn inside_state(home: &Path, app: &Path, exe: Option<&Path>) -> crate::manage::Inside {
      use crate::manage::Inside;
      if !crate::inside::is_on(home) {
         return if crate::inside::is_stable(app) {
            Inside::Off
         } else {
            Inside::Unavailable
         };
      }
      if exe.is_some_and(crate::inside::is_edited) {
         Inside::On
      } else {
         Inside::Waiting
      }
   }

   /// Has Discord load Pandacord however it is started, or stops that. A
   /// running Discord can't be edited, so then it waits for the next start.
   fn turn_inside(local: &Path, home: &Path, app: &Path, on: bool) -> misstep::Result<()> {
      const LATER: &str = "It takes effect the next time you start Discord with Pandacord.";
      if on
         && !ask(
            "Load Pandacord inside Discord?\n\nPandacord then loads even when something other than \
             its own shortcut opens Discord. It changes one byte of your Discord.exe and adds a \
             version.dll beside it, which breaks the file's signature, so an antivirus may ask about \
             it. It only does this on Discord Stable versions Pandacord supports, and turning it off \
             or uninstalling puts the original back.",
            "Turn on",
         )
      {
         return Ok(());
      }
      crate::inside::turn(home, on).context("Pandacord couldn't save that setting.")?;
      if !on {
         let open = restore_all(local, app)?;
         if open {
            inform(&format!(
               "Discord no longer loads Pandacord by itself.\n\nDiscord is open, so its file is put \
                back later. {LATER}"
            ));
         }
         return Ok(());
      }
      if crate::discord::phoenix(app).is_some_and(|exe| is_running(&exe)) {
         inform(&format!(
            "Pandacord will load inside Discord.\n\nDiscord is open right now. {LATER}"
         ));
         return Ok(());
      }
      if let Err(err) = sync_inside(home, app) {
         crate::inside::turn(home, false)?;
         return Err(err.context("Pandacord couldn't set up Discord, so this stays off."));
      }
      if !crate::discord::phoenix(app).is_some_and(|exe| crate::inside::is_edited(&exe)) {
         inform(
            "Pandacord doesn't support this Discord version yet.\n\nThe setting stays on, and \
             Pandacord sets Discord up once it does. Until then, open Discord with Pandacord's \
             shortcut.",
         );
      }
      Ok(())
   }

   fn is_running(exe: &Path) -> bool {
      let open = running(exe);
      let any = !open.is_empty();
      finish(open, false);
      any
   }

   /// Brings the closed Discord in `app` in line with the setting: one that
   /// loads Pandacord by itself, when it is a Stable build the site lists as
   /// tested, or the one Discord shipped. Offline a build that isn't set up yet
   /// stays as it is.
   fn sync_inside(home: &Path, app: &Path) -> misstep::Result<()> {
      let Some(exe) = crate::discord::phoenix(app) else {
         return Ok(());
      };
      if !crate::inside::is_on(home) {
         return Ok(crate::inside::restore(&exe)?);
      }
      if crate::inside::is_edited(&exe) || !crate::inside::is_stable(app) {
         return Ok(());
      }
      let site = site()?;
      let pins = crate::http::text(&format!("{site}/discord.json"), Duration::from_secs(10))?;
      let supported = crate::discord::version(&exe)
         .is_some_and(|version| crate::loaders::tested(&pins, PLATFORM, &version));
      if !supported {
         return Ok(());
      }
      Ok(crate::inside::edit(&exe, &library(&site, home)?)?)
   }

   /// `crates/version-dll` as the site lists it, kept in `home`.
   fn library(site: &str, home: &Path) -> misstep::Result<Vec<u8>> {
      let manifest = crate::http::text(&format!("{site}/version.json"), Duration::from_secs(10))?;
      let expected = listed_crc(&manifest, LIBRARY_ASSET)
         .context("Pandacord's site doesn't have the file this needs yet")?;
      let kept = home.join(crate::inside::KEPT);
      if let Ok(bytes) = fs::read(&kept)
         && crc32fast::hash(&bytes) == expected
      {
         return Ok(bytes);
      }
      let fresh = home.join(format!("{}.{}.new", crate::inside::KEPT, std::process::id()));
      let url = format!("{site}/plugins/{LIBRARY_ASSET}");
      let read = crate::http::download(&url, &fresh, Duration::from_secs(60))
         .and_then(|()| Ok(fs::read(&fresh)?));
      let _ = fs::remove_file(&fresh);
      let bytes = read?;
      if crc32fast::hash(&bytes) != expected || !crate::inside::is_library(&bytes) {
         misstep::bail!("the downloaded {LIBRARY_ASSET} is not the one version.json lists");
      }
      fs::write(kept, &bytes)?;
      Ok(bytes)
   }

   /// The running Discords that have Pandacord's files open or load it by
   /// themselves, with their helper processes.
   fn using_pandacord(local: &Path, app: &Path) -> Vec<(Handle, u32)> {
      let mut using = Vec::new();
      for app in crate::discord::installs(local).into_iter().chain([app.to_owned()]) {
         let Some(exe) = crate::discord::phoenix(&app) else {
            continue;
         };
         let open = running(&exe);
         if crate::inside::is_edited(&exe)
            || open.iter().any(|&(_, pid)| has_module(pid, "phoenix.dll".as_ref()))
         {
            using.extend(open);
         } else {
            finish(open, false);
         }
      }
      using
   }

   /// Deletes `home`, trying for a few seconds: a program that just closed, or
   /// an antivirus reading a file, can hold it a moment longer.
   fn remove_home(home: &Path) -> io::Result<()> {
      for _ in 0..15 {
         match fs::remove_dir_all(home) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
               thread::sleep(Duration::from_millis(200));
            },
            done => return done,
         }
      }
      fs::remove_dir_all(home)
   }

   /// Puts back every Discord that loads Pandacord by itself. True when one is
   /// open and has to wait.
   fn restore_all(local: &Path, app: &Path) -> misstep::Result<bool> {
      let mut open = false;
      for app in crate::discord::installs(local).into_iter().chain([app.to_owned()]) {
         let Some(exe) = crate::discord::phoenix(&app) else {
            continue;
         };
         if is_running(&exe) {
            open |= crate::inside::is_edited(&exe);
         } else {
            crate::inside::restore(&exe)
               .with_context(|| format!("Pandacord couldn't put {} back.", exe.display()))?;
         }
      }
      Ok(open)
   }

   /// `--edit-discord <pid>`: once Discord, process `pid`, has closed, sets up the
   /// build its updater brought. Its updater checks the signature of a build
   /// it is about to switch to, so never sooner.
   fn edit_after(local: &Path, home: &Path, pid: u32) -> misstep::Result<()> {
      wait_for_exit(pid, None);
      let app = env::var_os(DISCORD_VAR)
         .filter(|dir| !dir.is_empty())
         .and_then(|dir| crate::discord::app_in(Path::new(&dir)))
         .or_else(|| saved_app(home))
         .unwrap_or_else(|| default_app(local));
      sync_inside(home, &app)
   }

   /// Puts back the shortcuts that are missing and says whether the plugin
   /// runtime is there. It downloads nothing itself: the next start
   /// of Discord fetches a missing one.
   fn repair(home: &Path, app: &Path) {
      let launcher = home.join("pandacord.exe");
      let mut notes = Vec::new();
      match crate::shortcuts::sync(app, &launcher, false) {
         Ok(()) => notes.push("Shortcuts: all there.".to_owned()),
         Err(err) => notes.push(format!("Shortcuts: couldn't be checked ({err:#}).")),
      }
      if saved_app(home).as_deref() == Some(app)
         && let Err(err) = crate::shortcuts::route(app, &launcher)
      {
         notes.push(format!("Discord's own shortcuts: couldn't be pointed here ({err:#})."));
      }
      let dll = home.join("phoenix.dll");
      if dll.is_file() {
         notes.push("Plugin runtime: present.".to_owned());
      } else {
         notes.push(format!(
            "Plugin runtime: missing. Pandacord downloads it to {} the next time it starts \
             Discord.",
            dll.display()
         ));
      }
      inform(&notes.join("\n"));
   }

   /// Uninstalls from a copy of this launcher, so the one in `home` is free
   /// to delete: a running program can't remove its own file.
   fn uninstall_from_outside(local: &Path, home: &Path) -> misstep::Result<()> {
      let me = env::current_exe()?;
      if me.parent().is_some_and(|dir| same_file(dir, home)) {
         let copy = env::temp_dir().join("pandacord-uninstall.exe");
         fs::copy(&me, &copy)
            .context("Pandacord couldn't prepare to uninstall itself. Try again from a copy of it.")?;
         Command::new(&copy)
            .arg("--wait-pid")
            .arg(std::process::id().to_string())
            .arg("--uninstall")
            .spawn()
            .context("Pandacord couldn't start its uninstaller.")?;
      } else {
         uninstall(local, home, None)?;
      }
      Ok(())
   }

   /// What the launcher does after `modes`.
   enum Next {
      Exit,
      /// Start Discord Phoenix, past the access gate only with `no_runtime`.
      Start { no_runtime: bool },
   }

   /// `--edit-discord`, `--manage` and `--switch`, which come after `--discord`.
   fn modes(
      local: &Path,
      home: &Path,
      args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
   ) -> misstep::Result<Next> {
      if args.next_if(|arg| arg == "--edit-discord").is_some() {
         let pid = args
            .next()
            .and_then(|pid| pid.to_str()?.parse().ok())
            .context("--edit-discord needs a process id")?;
         // Nobody is there to read an error, and the launcher's next start tries
         // again.
         let _ = edit_after(local, home, pid);
         return Ok(Next::Exit);
      }
      if args.next_if(|arg| arg == "--manage").is_some() {
         return manage(local, home);
      }
      match switch_arg(args)? {
         Some(Switch::Stock) => {
            switch_to_stock(local)?;
            Ok(Next::Exit)
         },
         Some(Switch::Phoenix) if !close_stock(local) => Ok(Next::Exit),
         Some(Switch::Phoenix) | None => Ok(Next::Start { no_runtime: false }),
      }
   }

   /// `--switch phoenix`: closes the standard Discord installs that run. False
   /// when the user wants them left open, so Phoenix is not started.
   fn close_stock(local: &Path) -> bool {
      for stock in crate::stock::find(local) {
         let open = running(&stock.exe);
         if open.is_empty() {
            continue;
         }
         let agreed = ask(
            &format!(
               "{} is running.\n\nClose it to start Discord Phoenix? A call you are in will end. \
                Its login and settings stay.",
               stock.label
            ),
            "Close and switch",
         );
         finish(open, agreed);
         if !agreed {
            return false;
         }
      }
      true
   }

   /// `--switch stock`: closes Discord Phoenix, after asking, then starts the
   /// standard Discord.
   fn switch_to_stock(local: &Path) -> misstep::Result<()> {
      let Some(stock) = crate::stock::find(local).into_iter().next() else {
         alert(
            "Pandacord found no standard Discord to switch to.\n\nInstall it from discord.com, then \
             try again.",
         );
         return Ok(());
      };
      if let Some(exe) = crate::discord::client(&default_app(local)) {
         let open = running(&exe);
         if !open.is_empty() {
            let agreed = ask(
               &format!(
                  "Discord Phoenix is running.\n\nClose it to start {}? A call you are in will end. \
                   Its login and settings stay.",
                  stock.label
               ),
               "Close and switch",
            );
            finish(open, agreed);
            if !agreed {
               return Ok(());
            }
         }
      }
      stock
         .start()
         .with_context(|| format!("Pandacord couldn't start {}.", stock.label))?;
      Ok(())
   }

   /// Whether `args` hand the launcher a DLL: a dev run, which installs
   /// nothing, so it starts the saved Discord like the installed launcher.
   fn dev_run(args: &[OsString]) -> bool {
      args
         .iter()
         .take_while(|arg| *arg != "--")
         .any(|arg| is_dll(arg))
   }

   fn is_dll(arg: &OsStr) -> bool {
      Path::new(arg)
         .extension()
         .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
   }

   /// Where the launcher saves the Discord install it starts.
   const DISCORD_FILE: &str = "discord.txt";

   /// The official installer's Discord, when nothing else names one.
   fn default_app(local: &Path) -> PathBuf {
      local.join(r"DiscordPhoenix\app")
   }

   /// The saved Discord install, while it still holds Phoenix.
   fn saved_app(home: &Path) -> Option<PathBuf> {
      let saved = PathBuf::from(fs::read_to_string(home.join(DISCORD_FILE)).ok()?.trim());
      if let Some(app) = crate::discord::app_in(&saved) {
         return Some(app);
      }
      // A saved channel install whose builds can't be listed (Windows lets
      // known files open without list access) stays picked, rather than
      // discovering and launching a different install. Any other saved path
      // without Phoenix falls through to discovery.
      saved.join("Update.exe").is_file().then_some(saved)
   }

   fn save_app(home: &Path, app: &Path) {
      let saved = crate::discord::saved_path(app);
      let _ = fs::create_dir_all(home)
         .and_then(|()| fs::write(home.join(DISCORD_FILE), saved.as_os_str().as_encoded_bytes()));
   }

   /// The folder holding Discord's executable: `--discord`'s, saved when this
   /// run installs Pandacord, else `PANDACORD_DISCORD`'s, else the saved one
   /// unless this run installs, else the only Phoenix install found or the
   /// one the user picks, which is saved. With none found, the one the user
   /// installs. `None` when the user closed a picker.
   fn discord_app(
      local: &Path,
      home: &Path,
      asked: Option<PathBuf>,
      installing: bool,
   ) -> misstep::Result<Option<PathBuf>> {
      let var = env::var_os(DISCORD_VAR)
         .filter(|dir| !dir.is_empty())
         .map(PathBuf::from);
      let app = if let Some(dir) = asked {
         let app = crate::discord::app_in(&dir);
         if installing && let Some(app) = &app {
            save_app(home, app);
         }
         app.unwrap_or(dir)
      } else if let Some(dir) = var {
         crate::discord::app_in(&dir).unwrap_or(dir)
      } else if let Some(app) = saved_app(home).filter(|_| !installing) {
         app
      } else {
         let mut found = crate::discord::installs(local);
         let picked = match found.len() {
            0 => {
               let app = default_app(local);
               // Never over a Discord already there.
               let missing = crate::discord::client(&app).is_none();
               if missing && install_discord(local, home)?.is_none() {
                  return Ok(None);
               }
               return Ok(Some(app));
            },
            1 => 0,
            _ => {
               let Some(picked) = pick(&found, &default_app(local)) else {
                  return Ok(None);
               };
               picked
            },
         };
         let app = found.swap_remove(picked);
         save_app(home, &app);
         app
      };
      // The channel install rather than its build, so a restart after
      // Discord's updater added a build starts the newest.
      // SAFETY: the launcher is single-threaded.
      unsafe { env::set_var(DISCORD_VAR, crate::discord::saved_path(&app)) };
      Ok(Some(app))
   }

   /// Asks which of several Discord installs to start, by index. `None` when
   /// the user cancels. Without the window it takes `default`, the
   /// official installer's, when found, else the first, and says so.
   fn pick(apps: &[PathBuf], default: &Path) -> Option<usize> {
      let labels: Vec<String> = apps
         .iter()
         .map(|app| {
            let version = crate::discord::phoenix(app)
               .and_then(|exe| crate::discord::version(&exe))
               .unwrap_or_else(|| "of an unknown version".to_owned());
            format!("Discord {version}\n{}", app.display())
         })
         .collect();
      let picked = pick_one(
         "Which Discord should Pandacord start?",
         "Pandacord found more than one Discord Phoenix install and starts the one you pick from \
          now on. Run the Pandacord installer again to switch.",
         &labels,
      );
      match picked {
         Choice::Picked(index) => Some(index),
         Choice::Closed => None,
         Choice::NoWindow => {
            let index = apps.iter().position(|app| app == default).unwrap_or(0);
            alert(&format!(
               "Pandacord found {} Discord Phoenix installs and starts the one in {}.\n\nRun the \
                Pandacord installer with --discord <folder> to start another.",
               apps.len(),
               apps[index].display()
            ));
            Some(index)
         },
      }
   }

   /// Asks which of `labels` to take, each a title and a note.
   fn pick_one(title: &str, text: &str, labels: &[String]) -> Choice {
      let mut items: Vec<Item> = labels
         .iter()
         .map(|label| Item::new(Look::Row, label))
         .collect();
      items.push(Item::new(Look::Plain, "Cancel"));
      match crate::window::show(&Page {
         title: title.to_owned(),
         text: text.to_owned(),
         items,
      }) {
         Choice::Picked(index) if index == labels.len() => Choice::Closed,
         choice => choice,
      }
   }

   /// Runs `work` on another thread while the window shows how it goes. `None`
   /// when the user canceled, which `work` sees in its `Progress`. Without the
   /// window it waits for `work` unseen.
   fn progress<T: Send>(
      title: &str,
      work: impl FnOnce(&crate::install::Progress) -> misstep::Result<T> + Send,
   ) -> Option<misstep::Result<T>> {
      let state = crate::install::Progress::default();
      let finished = AtomicBool::new(false);
      thread::scope(|scope| {
         let worker = scope.spawn(|| {
            let result = work(&state);
            finished.store(true, Ordering::Release);
            result
         });
         let canceled = crate::window::watch(title, &state, &finished);
         if canceled {
            state.cancel.store(true, Ordering::Relaxed);
         }
         let result = worker
            .join()
            .unwrap_or_else(|_| Err(misstep::report!("the install stopped unexpectedly")));
         (!canceled).then_some(result)
      })
   }

   /// Whether a self-update started this launcher. Removed, so Discord and the
   /// launcher an in-app restart starts don't inherit it.
   fn take_self_updated() -> bool {
      let self_updated = env::var_os(SELF_UPDATED).is_some();
      // SAFETY: the launcher is single-threaded.
      unsafe { env::remove_var(SELF_UPDATED) };
      self_updated
   }

   /// `launcher.conf` in Pandacord's home beside `app`'s data, which its
   /// settings write (`crates/runtime-desktop/src/config.rs`).
   fn conf_path(local: &Path, app: &Path) -> PathBuf {
      crate::discord::data_dir(local, app)
         .join("pandacord")
         .join("launcher.conf")
   }

   /// Moves an install's folder from its old name to Pandacord's the first time the
   /// launcher runs, so the plugins and settings in it carry over. The old
   /// launcher in it is dropped, and the loader there is replaced by the next
   /// build's, since an old loader still looks for the old data folder.
   fn migrate_home(local: &Path, home: &Path) {
      let old = local.join("Sunbird");
      if !home.exists() && old.is_dir() && fs::rename(&old, home).is_ok() {
         let _ = fs::remove_file(home.join("sunbird.exe"));
      }
   }

   /// The same for Phoenix's data folder, which holds the plugins, settings and
   /// locators, and for the shortcuts and autostart entry the old name made.
   fn migrate_data(local: &Path, app: &Path) {
      /// `HKEY_CURRENT_USER`, a sign-extended predefined handle.
      const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
      let data = crate::discord::data_dir(local, app);
      let (old, new) = (data.join("sunbird"), data.join("pandacord"));
      if !new.exists()
         && old.is_dir()
         && let Err(err) = fs::rename(&old, &new)
      {
         alert(&format!(
            "Pandacord couldn't move {} to {} ({err}). Quit Discord and try again.",
            old.display(),
            new.display()
         ));
      }
      let _ = crate::shortcuts::remove_legacy();
      // SAFETY: both strings are NUL-terminated and outlive the call. A value
      // that isn't there is not an error worth reporting.
      unsafe {
         RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
            wide("Sunbird").as_ptr(),
         );
      }
   }

   pub fn run() -> misstep::Result<()> {
      let local = env::var_os("LOCALAPPDATA")
         .filter(|dir| !dir.is_empty())
         .map(PathBuf::from)
         .context("Windows didn't say where your AppData folder is (LOCALAPPDATA is unset).")?;
      let home = local.join("Pandacord");
      let self_updated = take_self_updated();
      let mut args = env::args_os().skip(1).peekable();
      if let Some(pid) = wait_pid(&mut args)? {
         wait_for_exit(pid, Some(Duration::from_secs(15)));
      }
      let asked_app = discord_arg(&mut args)?;
      let Next::Start { mut no_runtime } = modes(&local, &home, &mut args)? else {
         return Ok(());
      };
      if args.peek().is_some_and(|arg| arg == "--uninstall") {
         return uninstall(&local, &home, asked_app.as_deref());
      }
      if args.peek().is_some_and(|arg| arg == "--install-discord") {
         return reinstall_discord(&local, &home);
      }
      let args: Vec<OsString> = args.collect();
      migrate_home(&local, &home);
      let installing =
         !dev_run(&args) && !same_file(&env::current_exe()?, &home.join("pandacord.exe"));
      let mut args = args.into_iter().peekable();
      let Some(app) = discord_app(&local, &home, asked_app, installing)? else {
         return Ok(());
      };
      migrate_data(&local, &app);
      while args
         .next_if(|arg| arg == "--no-runtime" || arg == "--gate-only")
         .is_some()
      {
         no_runtime = true;
      }
      let exe = phoenix_exe(&app)?;
      let explicit = args.next_if(|arg| is_dll(arg));
      while args
         .next_if(|arg| arg == "--no-runtime" || arg == "--gate-only")
         .is_some()
      {
         no_runtime = true;
      }
      let launcher = if explicit.is_some() {
         env::current_exe()?
      } else {
         home.join("pandacord.exe")
      };
      let dll = if let Some(path) = &explicit {
         PathBuf::from(path)
      } else if let Some(dll) = install(&local, &home, &app, self_updated)? {
         dll
      } else {
         return Ok(());
      };
      let dll = dll
         .canonicalize()
         .context("Pandacord couldn't find its phoenix.dll. Open Pandacord again to download it.")?;
      args.next_if(|arg| arg == "--");
      let args: Vec<OsString> = args.collect();

      if !close_running(&exe, &app, &dll, &args, no_runtime)? {
         return Ok(());
      }
      if let Err(err) = crate::discord::apply(&home, &app) {
         alert(&format!("{err:#}"));
      }
      // An update may have renamed the executable.
      let exe = crate::discord::client(&app).unwrap_or(exe);
      // Discord starts with Pandacord either way.
      if let Err(err) = sync_inside(&home, &app) {
         println!("{} is left as it is: {err:#}", exe.display());
      }
      crate::window::close();
      set_restart_env(&launcher, explicit.as_ref().map(|_| dll.as_path()), no_runtime);
      launch(&exe, &app, &dll, &args).context(
         "Pandacord couldn't start Discord. If an antivirus blocked it, allow Pandacord and open it \
          again.",
      )
   }

   /// Closes a Discord that runs without what this start brings, after asking.
   /// False when it stays open: a second Discord hands off to the running one
   /// and exits, so Pandacord would never run in the Discord the user sees.
   fn close_running(
      exe: &Path,
      app: &Path,
      dll: &Path,
      args: &[OsString],
      no_runtime: bool,
   ) -> misstep::Result<bool> {
      let open = running(exe);
      if !open.is_empty() {
         let dll_name = dll.file_name().unwrap_or_default();
         let with_pandacord = open.iter().any(|&(_, pid)| has_module(pid, dll_name));
         let restart = if no_runtime {
            ask(
               "Discord is already running.\n\nRestart it without the Pandacord plugin runtime? A \
                call you are in will end.",
               "Restart Discord",
            )
         } else {
            !with_pandacord
               && ask(
                  "Discord is already running without Pandacord.\n\nRestart it with Pandacord? A call \
                   you are in will end.",
                  "Restart Discord",
               )
         };
         finish(open, restart);
         if !restart {
            // Brings the running Discord forward, or leaves it as the user chose.
            if with_pandacord {
               Command::new(exe)
                  .args(args)
                  .current_dir(app)
                  .env(LAUNCHED, "1")
                  .spawn()?;
            }
            return Ok(false);
         }
      }
      Ok(true)
   }

   /// `--install-discord`: installs the build the user picks in place of the
   /// official installer's Discord, without starting it.
   fn reinstall_discord(local: &Path, home: &Path) -> misstep::Result<()> {
      let app = default_app(local);
      if let Some(version) = install_discord(local, home)? {
         inform(&format!(
            "Discord {version} is installed.\n\nIt is in {}.",
            app.display()
         ));
      }
      Ok(())
   }

   /// Installs the Discord Phoenix build the user picks into the official
   /// installer's folder, in place of any there, and saves it as the one to
   /// start. Discord's data beside it stays. The installed version, `None`
   /// when the user canceled.
   fn install_discord(local: &Path, home: &Path) -> misstep::Result<Option<String>> {
      let app = default_app(local);
      let installed = crate::discord::phoenix(&app).and_then(|exe| crate::discord::version(&exe));
      let pins = site().ok().map(|site| format!("{site}/discord.json"));
      let listed = progress("Looking up Discord's versions", |_| {
         Ok(crate::install::builds(pins.as_deref(), PLATFORM))
      });
      let Some(builds) = listed.transpose()? else {
         return Ok(None);
      };
      let Some(first) = builds.first() else {
         misstep::bail!(
            "Pandacord couldn't list Discord's builds, so Discord wasn't installed.\n\nCheck your \
             internet connection, then open Pandacord again."
         );
      };
      let labels: Vec<String> = builds
         .iter()
         .map(|build| build_label(build, installed.as_deref()))
         .collect();
      let content = installed.as_ref().map_or_else(
         || {
            format!(
               "Discord Phoenix isn't installed. Pandacord downloads the build you pick from \
                Discord's servers into {}.",
               app.display()
            )
         },
         |version| {
            format!(
               "This replaces Discord {version} in {}. Your login and settings stay.",
               app.display()
            )
         },
      );
      let picked = match pick_one("Which Discord should Pandacord install?", &content, &labels) {
         Choice::Picked(index) => index,
         Choice::Closed => return Ok(None),
         Choice::NoWindow => {
            let version = &first.package.version;
            if !ask(
               &format!("Install Discord {version} into {}?", app.display()),
               "Install",
            ) {
               return Ok(None);
            }
            0
         },
      };
      let package = &builds[picked].package;
      let version = &package.version;
      let work = app.with_file_name("app.pandacord-install");
      let staged = progress(&format!("Installing Discord {version}"), |progress| {
         crate::install::stage(package, &work, progress)
      });
      let placed = match staged {
         None => Ok(false),
         Some(Err(err)) => {
            Err(err.context(format!(
               "Pandacord couldn't download Discord {version}.\n\nCheck your internet connection, \
                then open Pandacord again."
            )))
         },
         Some(Ok(staged)) => {
            (|| -> misstep::Result<bool> {
               crate::install::replace(&staged, &app, &work.join("old")).with_context(|| {
                  format!(
                     "Pandacord couldn't put Discord {version} in {}. Quit Discord, then try again.",
                     app.display()
                  )
               })?;
               Ok(true)
            })()
         },
      };
      let _ = fs::remove_dir_all(&work);
      if !placed? {
         return Ok(None);
      }
      // What Pandacord staged for the Discord this replaced.
      let _ = fs::remove_dir_all(home.join("discord"));
      save_app(home, &app);
      if installed.is_some()
         && let Err(err) = crate::discord::carry_login()
      {
         alert(&format!("{err:#}"));
      }
      Ok(Some(version.clone()))
   }

   /// A command link for `build`: its version, then why it is offered.
   fn build_label(build: &crate::install::Build, installed: Option<&str>) -> String {
      let version = &build.package.version;
      let (mut title, note) = match build.source {
         crate::install::Source::Pinned => {
            let size = build.package.size.map_or_else(String::new, |size| {
               format!(", a {} MB download", size >> 20)
            });
            (
               format!("Discord {version} (recommended)"),
               format!("The build Pandacord is tested with{size}"),
            )
         },
         crate::install::Source::Latest(channel) => {
            (
               format!("Discord {version}"),
               format!("The newest build on Discord's {channel} channel"),
            )
         },
      };
      if installed == Some(version.as_str()) {
         title.push_str(", installed");
      }
      format!("{title}\n{note}")
   }

   /// Phoenix's executable in `app`, or why there is none.
   fn phoenix_exe(app: &Path) -> misstep::Result<PathBuf> {
      if let Some(exe) = crate::discord::phoenix(app) {
         return Ok(exe);
      }
      if crate::discord::client(app).is_some() {
         misstep::bail!(
            "{} holds the Electron Discord app. Pandacord runs on Discord Phoenix only.",
            app.display()
         );
      }
      misstep::bail!(
         "Discord Phoenix is not installed in {}. Install it first, then open Pandacord again.",
         app.display()
      );
   }

   fn set_restart_env(launcher: &Path, explicit_dll: Option<&Path>, no_runtime: bool) {
      let mut restart_args = Vec::new();
      if no_runtime {
         restart_args.extend("--no-runtime ".encode_utf16());
      }
      if let Some(dll) = explicit_dll {
         append_quoted(&mut restart_args, dll.as_os_str());
         restart_args.push(u16::from(b' '));
      }
      restart_args.extend("--".encode_utf16());
      // SAFETY: the launcher is single-threaded. Discord and its restart helper
      // inherit these settings with the rest of the environment.
      unsafe {
         env::set_var(LAUNCHED, "1");
         env::set_var("PANDACORD_RESTART_EXE", launcher);
         env::set_var("PANDACORD_RESTART_ARGS", OsString::from_wide(&restart_args));
         if no_runtime {
            env::set_var("PANDACORD_GATE_ONLY", "1");
         }
      }
   }

   fn launch(
      exe: &Path,
      app: &Path,
      dll: &Path,
      args: &[OsString],
   ) -> misstep::Result<()> {
      let mut command = Vec::new();
      append_quoted(&mut command, exe.as_os_str());
      for arg in args {
         command.push(u16::from(b' '));
         append_quoted(&mut command, arg);
      }
      command.push(0);

      // STARTUPINFOW is 104 bytes on x64 and only `cb` must be set.
      let mut startup = [0u64; 13];
      startup[0] = 104;
      let mut info = ProcessInformation {
         process:    ptr::null_mut(),
         thread:     ptr::null_mut(),
         process_id: 0,
         thread_id:  0,
      };
      // SAFETY: every pointer is valid for the call and the strings are
      // NUL-terminated.
      check(unsafe {
         CreateProcessW(
            wide(exe).as_ptr(),
            command.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_SUSPENDED,
            ptr::null(),
            wide(app).as_ptr(),
            startup.as_ptr().cast(),
            &raw mut info,
         ) != 0
      })?;

      let queued = queue_load(&info, &wide(dll));
      if queued.is_err() {
         // SAFETY: `info.process` is the suspended child created above.
         unsafe { TerminateProcess(info.process, 1) };
      } else {
         // SAFETY: `info.thread` is the child's suspended main thread.
         unsafe { ResumeThread(info.thread) };
      }
      // SAFETY: both handles came from CreateProcessW and are closed once.
      unsafe {
         CloseHandle(info.thread);
         CloseHandle(info.process);
      }
      queued?;
      println!(
         "started Discord (pid {}) with {}",
         info.process_id,
         dll.display()
      );
      Ok(())
   }

   /// Copies `dll` into the child and queues `LoadLibraryW` on its main
   /// thread. kernel32 sits at the same address in every process of a boot.
   fn queue_load(info: &ProcessInformation, dll: &[u16]) -> io::Result<()> {
      let size = size_of_val(dll);
      // SAFETY: `info.process` is a live process handle with full access.
      let remote = unsafe {
         VirtualAllocEx(
            info.process,
            ptr::null(),
            size,
            MEM_COMMIT_RESERVE,
            PAGE_READWRITE,
         )
      };
      check(!remote.is_null())?;
      // SAFETY: `remote` holds `size` bytes and `dll` is `size` bytes long.
      check(unsafe {
         WriteProcessMemory(
            info.process,
            remote,
            dll.as_ptr().cast(),
            size,
            ptr::null_mut(),
         ) != 0
      })?;
      // SAFETY: kernel32 is always loaded and the names are NUL-terminated.
      let load = unsafe {
         GetProcAddress(
            GetModuleHandleW(wide("kernel32.dll").as_ptr()),
            c"LoadLibraryW".as_ptr().cast(),
         )
      };
      check(!load.is_null())?;
      // SAFETY: LoadLibraryW takes one pointer argument, as an APC does.
      check(unsafe { QueueUserAPC(load, info.thread, remote as usize) } != 0)
   }

   /// Copies this launcher into `home`, adds its shortcuts once, and brings
   /// the launcher and `phoenix.dll` up to the site's versions. A failed
   /// update keeps what is already there, so Pandacord still starts offline.
   /// `None` when a newer launcher took over the start. A Discord build in `app`
   /// the newest loader no longer runs on gets the one the site keeps for it.
   /// One older than the site's pin keeps a loader that downloads that pin until
   /// it is staged.
   fn install(
      local: &Path,
      home: &Path,
      app: &Path,
      self_updated: bool,
   ) -> misstep::Result<Option<PathBuf>> {
      fs::create_dir_all(home)?;
      let launcher = home.join("pandacord.exe");
      // What the last self-update moved aside, once that launcher exited.
      let _ = fs::remove_file(home.join("pandacord.exe.old"));
      let me = env::current_exe()?;
      let copied = !same_file(&me, &launcher);
      if copied {
         fs::copy(&me, &launcher).with_context(|| {
            format!("Pandacord couldn't install itself into {}.", home.display())
         })?;
         // Missing shortcuts never stop Discord from starting, and a shortcut
         // the user deleted stays deleted until they run the installer again.
         let _ = crate::shortcuts::sync(app, &launcher, false);
      }
      // Discord's own shortcuts start it at the access gate while this fails.
      // Routed shortcuts start the saved install, so only its are routed.
      if saved_app(home).as_deref() == Some(app) {
         let _ = crate::shortcuts::route(app, &launcher);
      }
      // The old shortcuts stay while nothing else opens the installer window.
      if crate::apps::list(home, &launcher).is_ok() {
         let _ = crate::shortcuts::remove_extras();
      }
      let dll = home.join("phoenix.dll");
      let auto = auto_update(local, app);
      let installed = fs::read_to_string(home.join("version.txt")).unwrap_or_default();
      // A missing DLL is always downloaded, whatever the setting says.
      if dll.is_file() && !auto {
         return Ok(Some(dll));
      }
      let updated = site().and_then(|site| {
         let manifest =
            crate::http::text(&format!("{site}/version.json"), Duration::from_secs(10))?;
         // A failed self-update never stops Discord from starting with this
         // launcher.
         if auto
            && !self_updated
            && let Some(expected) = listed_crc(&manifest, LAUNCHER_ASSET)
            && self_update(&site, &launcher, expected).unwrap_or(false)
         {
            return Ok(false);
         }
         let build = crate::discord::effective(home, app);
         let mapped = build
            .as_deref()
            .and_then(|build| crate::loaders::mapped(&manifest, build, PLATFORM));
         let source = if let Some(old) = mapped {
            Source {
               url:     format!("{site}/loaders/{}/{LOADER_ASSET}", old.release),
               version: old.version,
               crc:     old.crc,
            }
         } else {
            let version = loader_version(&manifest).context("version.json has no loader")?;
            // A channel install is never staged into, so holding for its pin
            // would keep the old loader until Discord's own updater catches up.
            if installed.trim() != version
               && crate::channel::root(app).is_none()
               && fetches_discord(&dll)
               && let Some(pin) = waiting_for(&site, build.as_deref())
            {
               println!("keeping {} until Discord {pin} is staged", installed.trim());
               return Ok(true);
            }
            Source {
               url: format!("{site}/plugins/{LOADER_ASSET}"),
               version,
               crc: listed_crc(&manifest, LOADER_ASSET)
                  .context("version.json lists no CRC-32 for the loader")?,
            }
         };
         update(&source, home, &dll).map(|()| true)
      });
      match updated {
         Ok(false) => Ok(None),
         Err(err) if !dll.is_file() => {
            Err(err.context(
               "Pandacord couldn't download its files, so Discord wasn't started.\n\nCheck your \
                internet connection, then open Pandacord again. A Wi-Fi sign-in page or an \
                antivirus can also block the download.",
            ))
         },
         _ => Ok(Some(dll)),
      }
   }

   /// The Discord build `site`'s newest loader is released with, when
   /// `build`, the one this start runs, is older. Pandacord downloads that build
   /// in the background (`runtime-desktop/src/discord_update.rs`), and the
   /// start that installs it brings the loader too, so a new loader never runs
   /// on the Discord its release replaced. `None` offline or without a pin,
   /// which takes the newest loader as before.
   fn waiting_for(site: &str, build: Option<&str>) -> Option<String> {
      let build = build?;
      let pins = crate::http::text(&format!("{site}/discord.json"), Duration::from_secs(10)).ok()?;
      let pin = crate::loaders::pinned(&pins, PLATFORM)?;
      crate::loaders::older(build, pin).then(|| pin.to_owned())
   }

   /// Whether `dll` is a loader that downloads the pinned Discord by itself
   /// (`runtime-desktop/src/discord_update.rs`), and so may be kept until it
   /// has. An older one asks only once, so keeping it after that answer would
   /// never update Pandacord again.
   fn fetches_discord(dll: &Path) -> bool {
      const MARK: &[u8] = b"pandacord-fetches-discord;";
      fs::read(dll).is_ok_and(|bytes| bytes.windows(MARK.len()).any(|window| window == MARK))
   }

   /// Replaces `launcher` with the site's when its CRC-32 is not `expected`,
   /// and starts the new one with this one's arguments. True once it runs.
   fn self_update(site: &str, launcher: &Path, expected: u32) -> misstep::Result<bool> {
      if crc32fast::hash(&fs::read(launcher)?) == expected {
         return Ok(false);
      }
      let fresh = launcher.with_file_name(format!("pandacord.exe.{}.new", std::process::id()));
      let url = format!("{site}/plugins/{LAUNCHER_ASSET}");
      let installed = crate::http::download(&url, &fresh, Duration::from_secs(60)).and_then(|()| {
         if !is_launcher(&fs::read(&fresh)?, expected) {
            misstep::bail!("the downloaded pandacord.exe is not the one version.json lists");
         }
         Ok(replace(launcher, &fresh)?)
      });
      if installed.is_err() {
         let _ = fs::remove_file(&fresh);
      }
      installed?;
      Command::new(launcher)
         .args(env::args_os().skip(1))
         .env(SELF_UPDATED, "1")
         .spawn()?;
      Ok(true)
   }

   /// Whether `bytes` are a PE image with CRC-32 `expected`.
   fn is_launcher(bytes: &[u8], expected: u32) -> bool {
      bytes.starts_with(b"MZ") && crc32fast::hash(bytes) == expected
   }

   /// The CRC-32 `version.json` lists for `file`, in `launcher_crcs` or
   /// `loader_crcs`.
   fn listed_crc(manifest: &str, file: &str) -> Option<u32> {
      let key = format!("\"{file}\"");
      let rest = manifest[manifest.find(&key)? + key.len()..]
         .trim_start()
         .strip_prefix(':')?
         .trim_start();
      let end = rest
         .find(|c: char| !c.is_ascii_digit())
         .unwrap_or(rest.len());
      rest[..end].parse().ok()
   }

   /// Puts `fresh` in place of `dest`. Windows lets a running launcher or a
   /// mapped DLL be renamed but not overwritten, so `dest` moves aside to
   /// `.old`, and back when `fresh` can't take its place.
   fn replace(dest: &Path, fresh: &Path) -> io::Result<()> {
      let mut old = dest.as_os_str().to_owned();
      old.push(".old");
      let old = PathBuf::from(old);
      let _ = fs::remove_file(&old);
      let moved = dest.is_file();
      if moved {
         fs::rename(dest, &old)?;
      }
      if let Err(err) = fs::rename(fresh, dest) {
         if moved {
            let _ = fs::rename(&old, dest);
         }
         return Err(err);
      }
      // Fails while the old copy still runs; the next start removes it.
      let _ = fs::remove_file(&old);
      Ok(())
   }

   /// Whether `launcher.conf`, which Pandacord's settings write into its home
   /// (`crates/runtime-desktop/src/config.rs`), leaves updates on.
   fn auto_update(local: &Path, app: &Path) -> bool {
      fs::read_to_string(conf_path(local, app)).map_or(true, |text| auto_update_in(&text))
   }

   fn auto_update_in(conf: &str) -> bool {
      !conf.lines().any(|line| {
         line
            .split_once('=')
            .is_some_and(|(key, value)| key.trim() == "auto_update" && value.trim() == "false")
      })
   }

   fn same_file(a: &Path, b: &Path) -> bool {
      a.canonicalize()
         .ok()
         .zip(b.canonicalize().ok())
         .is_some_and(|(a, b)| a == b)
   }

   /// The loader this start wants: the site's newest, or the one it keeps for
   /// a Discord build the newest no longer runs on.
   struct Source<'a> {
      url:     String,
      version: &'a str,
      crc:     u32,
   }

   /// Downloads `phoenix.dll` when the wanted loader's version differs from
   /// the one recorded beside it. A running Discord keeps the old DLL mapped,
   /// which Windows lets us rename but not overwrite.
   fn update(source: &Source<'_>, home: &Path, dll: &Path) -> misstep::Result<()> {
      let version = source.version;
      let stamp = home.join("version.txt");
      if dll.is_file() && fs::read_to_string(&stamp).is_ok_and(|have| have.trim() == version) {
         return Ok(());
      }
      let expected = source.crc;
      // Per process, so a second launch mid-download writes its own file.
      let fresh = home.join(format!("phoenix.dll.{}.new", std::process::id()));
      // Discord waits on this download. With a DLL to fall back on, a slow one
      // gives up sooner; a first install has nothing else, so it keeps trying.
      let attempts = if dll.is_file() { 1 } else { 3 };
      let url = &source.url;
      let mut downloaded = crate::http::download(url, &fresh, Duration::from_secs(60));
      for _ in 1..attempts {
         if downloaded.is_ok() {
            break;
         }
         thread::sleep(Duration::from_secs(2));
         downloaded = crate::http::download(url, &fresh, Duration::from_secs(60));
      }
      if let Err(err) = downloaded {
         let _ = fs::remove_file(&fresh);
         return Err(err);
      }
      // A captive portal, a wrong deploy or a cut-off transfer still writes
      // its body here, and Discord then can't load it and shows the access
      // gate with no error.
      if !fs::read(&fresh).is_ok_and(|bytes| is_loader(&bytes, expected)) {
         let _ = fs::remove_file(&fresh);
         misstep::bail!("the downloaded phoenix.dll doesn't match the one version.json lists");
      }
      if let Err(install) = replace(dll, &fresh) {
         // A failed swap must not leave Pandacord without a DLL: the one moved
         // aside went back into place, and this launch carries on with it.
         let _ = fs::remove_file(&fresh);
         if dll.is_file() {
            return Ok(());
         }
         misstep::bail!("installing phoenix.dll failed: {install}");
      }
      fs::write(stamp, version)?;
      Ok(())
   }

   /// Whether `bytes` are a PE image with CRC-32 `expected`, carrying the
   /// version marker every loader is built with (`crates/runtime/src/update.rs`).
   fn is_loader(bytes: &[u8], expected: u32) -> bool {
      is_launcher(bytes, expected)
         && bytes
            .windows(16)
            .any(|window| window == b"phoenix-version:")
   }

   /// `"loader": "<version>"` from `version.json`.
   fn loader_version(manifest: &str) -> Option<&str> {
      let rest = &manifest[manifest.find("\"loader\"")? + 8..];
      let rest = &rest[rest.find('"')? + 1..];
      rest.get(..rest.find('"')?)
   }

   /// Removes the shortcuts and `home`. Files a running Discord or launcher
   /// still holds stay until they exit, and the user is told so. Discord's
   /// shortcuts go back to the install `asked` names, else the saved one,
   /// else the official installer's.
   fn uninstall(local: &Path, home: &Path, asked: Option<&Path>) -> misstep::Result<()> {
      /// `HKEY_CURRENT_USER`, a sign-extended predefined handle.
      const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
      let app = asked
         .and_then(crate::discord::app_in)
         .or_else(|| saved_app(home))
         .unwrap_or_else(|| default_app(local));
      // Windows won't delete a folder a program runs in. A shortcut starts the
      // launcher in its own, and the copy that uninstalls inherits that.
      env::set_current_dir(env::temp_dir())?;
      loop {
         let open = using_pandacord(local, &app);
         if open.is_empty() {
            break;
         }
         let close = ask(
            "Discord is running with Pandacord.\n\nPandacord can only be removed while Discord is \
             closed. Close it now? A call you are in will end.",
            "Close Discord",
         );
         finish(open, close);
         if !close {
            return Ok(());
         }
      }
      // First, since nothing is left to do it once the launcher is gone.
      restore_all(local, &app)?;
      let _ = crate::shortcuts::sync(&app, &home.join("pandacord.exe"), true);
      crate::apps::unlist();
      // SAFETY: both strings are NUL-terminated and outlive the call. A
      // value that isn't there is not an error worth reporting.
      unsafe {
         RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
            wide("Pandacord").as_ptr(),
         );
      }
      match remove_home(home) {
         Err(err) if err.kind() != io::ErrorKind::NotFound => {
            alert(&format!(
               "Pandacord is uninstalled, but one folder is left.\n\nAnother program is using \
                {}. Restart your PC, then delete that folder.\n\nDetails: {err}",
               home.display()
            ));
         },
         _ => inform("Pandacord is uninstalled.\n\nDiscord is as Discord shipped it."),
      }
      Ok(())
   }

   #[cfg(test)]
   mod tests {
      #[test]
      fn quotes_windows_arguments_for_restart() {
         for (arg, quoted) in [
            ("", r#""""#),
            ("two words", r#""two words""#),
            (r"C:\a b\", r#""C:\a b\\""#),
            (r#"a\"b"#, r#""a\\\"b""#),
         ] {
            let mut command = Vec::new();
            super::append_quoted(&mut command, arg.as_ref());
            assert_eq!(String::from_utf16(&command).unwrap(), quoted);
         }
      }

      #[test]
      fn reads_the_loader_version() {
         let manifest = "{\n  \"loader\": \"2026.11.23.2353-b51d77c\",\n  \"plugins\": {}\n}";
         assert_eq!(
            super::loader_version(manifest),
            Some("2026.11.23.2353-b51d77c")
         );
         assert_eq!(super::loader_version("{}"), None);
      }

      #[test]
      fn reads_listed_crcs() {
         const EXE: &str = "pandacord-windows-x86_64.exe";
         const DLL: &str = "phoenix-windows-x86_64.dll";
         let manifest = "{\n  \"loader\": \"1\",\n  \"loader_crcs\": {\n    \
                         \"phoenix-windows-x86_64.dll\": 169525743\n  },\n  \
                         \"launcher_crcs\": {\n    \"pandacord-linux.sh\": 7,\n    \
                         \"pandacord-windows-x86_64.exe\": 3735928559\n  },\n  \"plugins\": {}\n}";
         assert_eq!(super::listed_crc(manifest, EXE), Some(0xDEAD_BEEF));
         assert_eq!(super::listed_crc(manifest, DLL), Some(169_525_743));
         assert_eq!(super::listed_crc("{\"loader\": \"1\"}", DLL), None);
         assert_eq!(super::listed_crc("{\"pandacord-windows-x86_64.exe\": \"x\"}", EXE), None);
      }

      #[test]
      fn describes_errors_for_people() {
         use misstep::ResultExt as _;

         fn download() -> misstep::Result<()> {
            Err(std::io::Error::other("HTTP 404")).context("fetching version.json")?;
            Ok(())
         }
         let err = download().context("Pandacord couldn't download its files.").unwrap_err();
         assert_eq!(
            super::describe(&err),
            "Pandacord couldn't download its files.\n\nDetails: fetching version.json: HTTP 404"
         );
         let bare: misstep::Report = std::io::Error::other("no context").into();
         assert_eq!(super::describe(&bare), "no context");
      }

      #[test]
      fn checks_a_downloaded_launcher() {
         // The standard CRC-32 check value.
         assert_eq!(crc32fast::hash(b"123456789"), 0xCBF4_3926);
         let exe = b"MZ\x90\0rest";
         let crc = crc32fast::hash(exe);
         assert!(super::is_launcher(exe, crc));
         assert!(!super::is_launcher(exe, crc ^ 1));
         assert!(!super::is_launcher(b"<html>", crc32fast::hash(b"<html>")));
      }

      #[test]
      fn replaces_a_file_through_old() {
         let dir = std::env::temp_dir().join(format!("pandacord-replace-{}", std::process::id()));
         let _ = std::fs::remove_dir_all(&dir);
         std::fs::create_dir_all(&dir).unwrap();
         let dest = dir.join("pandacord.exe");
         let fresh = dir.join("pandacord.exe.1.new");
         std::fs::write(&dest, "old").unwrap();
         std::fs::write(&fresh, "new").unwrap();
         super::replace(&dest, &fresh).unwrap();
         assert_eq!(std::fs::read_to_string(&dest).unwrap(), "new");
         assert!(!fresh.exists() && !dir.join("pandacord.exe.old").exists());
         // Without a fresh file it fails, and the current one goes back.
         assert!(super::replace(&dest, &fresh).is_err());
         assert_eq!(std::fs::read_to_string(&dest).unwrap(), "new");
         std::fs::remove_dir_all(&dir).unwrap();
      }

      #[test]
      fn reads_auto_update_from_launcher_conf() {
         assert!(super::auto_update_in(""));
         assert!(super::auto_update_in("onboarded=true\nauto_update=true\n"));
         assert!(!super::auto_update_in(
            "onboarded=true\nauto_start=true\nauto_update=false\n"
         ));
         assert!(!super::auto_update_in("auto_update = false\r\n"));
      }

      #[test]
      fn takes_a_discord_folder() {
         let args = |list: &[&str]| {
            list
               .iter()
               .map(std::ffi::OsString::from)
               .collect::<Vec<_>>()
               .into_iter()
               .peekable()
         };
         let mut given = args(&["--discord", "C:\\Canary", "--", "x"]);
         assert_eq!(
            super::discord_arg(&mut given).unwrap(),
            Some("C:\\Canary".into())
         );
         assert_eq!(given.next().as_deref(), Some("--".as_ref()));
         assert_eq!(super::discord_arg(&mut args(&["x.dll"])).unwrap(), None);
         assert!(super::discord_arg(&mut args(&["--discord"])).is_err());
         assert!(super::discord_arg(&mut args(&["--discord", ""])).is_err());
      }

      #[test]
      fn takes_a_switch() {
         let args = |list: &[&str]| {
            list
               .iter()
               .map(std::ffi::OsString::from)
               .collect::<Vec<_>>()
               .into_iter()
               .peekable()
         };
         let mut given = args(&["--switch", "Stock", "--uninstall"]);
         assert_eq!(super::switch_arg(&mut given).unwrap(), Some(super::Switch::Stock));
         assert_eq!(given.next().as_deref(), Some("--uninstall".as_ref()));
         assert_eq!(
            super::switch_arg(&mut args(&["--switch", "phoenix"])).unwrap(),
            Some(super::Switch::Phoenix)
         );
         assert_eq!(super::switch_arg(&mut args(&["--", "x"])).unwrap(), None);
         assert!(super::switch_arg(&mut args(&["--switch", "canary"])).is_err());
         assert!(super::switch_arg(&mut args(&["--switch"])).is_err());
      }

      #[test]
      fn takes_a_wait_pid() {
         let args = |list: &[&str]| {
            list
               .iter()
               .map(std::ffi::OsString::from)
               .collect::<Vec<_>>()
               .into_iter()
               .peekable()
         };
         let mut given = args(&["--wait-pid", "4242", "--uninstall"]);
         assert_eq!(super::wait_pid(&mut given).unwrap(), Some(4242));
         assert_eq!(given.next().as_deref(), Some("--uninstall".as_ref()));
         assert_eq!(super::wait_pid(&mut args(&["--", "x"])).unwrap(), None);
         assert!(super::wait_pid(&mut args(&["--wait-pid", "nope"])).is_err());
         assert!(super::wait_pid(&mut args(&["--wait-pid"])).is_err());
      }

      #[test]
      fn waits_for_a_process_to_exit() {
         let started = std::time::Instant::now();
         super::wait_for_exit(u32::MAX, Some(std::time::Duration::from_secs(15)));
         assert!(started.elapsed() < std::time::Duration::from_secs(1));
         let mut child = std::process::Command::new("cmd")
            .args(["/c", "ping -n 2 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
         super::wait_for_exit(child.id(), None);
         assert!(child.try_wait().unwrap().is_some());
      }

      #[test]
      fn allows_https_or_localhost_sites() {
         for ok in [
            "https://pandaquilotl.github.io/pandacord-runtime",
            "http://127.0.0.1:8765",
            "http://localhost",
            "http://localhost/x",
         ] {
            assert!(super::site_allowed(ok), "{ok}");
         }
         for bad in [
            "http://pandaquilotl.github.io",
            "http://localhost.evil.com",
            "http://127.0.0.1.evil.com",
            "ftp://x",
         ] {
            assert!(!super::site_allowed(bad), "{bad}");
         }
      }
   }
}
