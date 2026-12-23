#[path = "../loader/winres.rs"] mod winres;

fn main() {
   winres::embed(
      winres::Kind::Dll,
      "version.dll",
      "Loads Pandacord inside Discord Phoenix",
      None,
      None,
   );
   // The probe takes its imports from System32 only, like Discord.exe.
   if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
      println!("cargo:rustc-link-arg-examples=/DEPENDENTLOADFLAG:0x800");
   }
}
