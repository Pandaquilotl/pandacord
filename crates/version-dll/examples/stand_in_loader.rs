//! Stands in for `phoenix.dll` in `tests/loads.rs`. Like the real one it does
//! its work in an APC, and leaves a variable the probe reads.

#[cfg(windows)]
#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(
   _: *mut std::ffi::c_void,
   reason: u32,
   _: *mut std::ffi::c_void,
) -> i32 {
   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn GetCurrentThread() -> *mut std::ffi::c_void;
      fn QueueUserAPC(
         function: unsafe extern "system" fn(usize),
         thread: *mut std::ffi::c_void,
         data: usize,
      ) -> u32;
   }

   unsafe extern "system" fn work(_: usize) {
      // Joining a thread deadlocks while the loader lock is held, as the real
      // loader's indexing would.
      let joined = std::thread::spawn(|| 1).join().is_ok();
      // SAFETY: that thread is gone, and the probe's own code hasn't run.
      unsafe { std::env::set_var("STAND_IN_LOADED", joined.to_string()) };
   }

   if reason == 1 {
      // SAFETY: `work` lives as long as this library, which is never unloaded.
      unsafe { QueueUserAPC(work, GetCurrentThread(), 0) };
   }
   1
}
