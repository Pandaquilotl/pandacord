#[path = "winres.rs"] mod winres;

use std::{
   env,
   fmt::Write as _,
   fs,
   path::{
      Path,
      PathBuf,
   },
};

/// The folder of `plugin-pack` output to build in. Without it the library
/// carries no plugins, which is enough for development.
const PLUGINS: &str = "PANDACORD_PLUGINS";

/// Writes the `(name, code)` slice `src/lib.rs` includes.
fn carry_plugins() {
   println!("cargo:rerun-if-env-changed={PLUGINS}");
   let mut files = Vec::new();
   if let Some(dir) = env::var_os(PLUGINS).filter(|dir| !dir.is_empty()) {
      let dir = fs::canonicalize(&dir).unwrap_or_else(|err| panic!("{PLUGINS}={dir:?}: {err}"));
      println!("cargo:rerun-if-changed={}", dir.display());
      files = fs::read_dir(&dir)
         .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect::<Result<_, _>>())
         .unwrap_or_else(|err| panic!("{}: {err}", dir.display()));
      files.retain(|path: &PathBuf| path.extension().is_some_and(|ext| ext == "wasm"));
      files.sort();
      assert!(!files.is_empty(), "{} has no .wasm files", dir.display());
   }
   let mut list = "&[\n".to_owned();
   for path in &files {
      println!("cargo:rerun-if-changed={}", path.display());
      let name = path.file_stem().and_then(|stem| stem.to_str()).expect("a UTF-8 plugin name");
      let path = path.to_str().expect("a UTF-8 plugin path");
      writeln!(list, "   ({name:?}, include_bytes!({path:?}).as_slice()),").unwrap();
   }
   list.push(']');
   let out = env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
   fs::write(Path::new(&out).join("plugins.rs"), list).expect("writing the plugin list");
}

fn main() {
   carry_plugins();
   winres::embed(
      winres::Kind::Dll,
      "phoenix.dll",
      "Pandacord runtime for Discord Phoenix",
      None,
      None,
   );
}
