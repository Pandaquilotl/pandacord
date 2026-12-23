//! `version.dll` itself, for `tests/loads.rs`: Cargo leaves examples where a
//! test can find them, but not the library.

#[path = "../src/lib.rs"]
mod library;
