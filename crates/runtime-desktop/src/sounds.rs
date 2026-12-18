//! The short sounds the `sound-<name>-<percent>` tweak plays, made here from
//! sine tones and played through `winmm`. Windows only.

use std::{
   collections::BTreeMap,
   f32::consts::TAU,
   sync::{
      Mutex,
      PoisonError,
      atomic::{
         AtomicBool,
         Ordering,
      },
   },
};

use phoenix_runtime::Sound;

const RATE: u32 = 22_050;
/// How loud a tone peaks at 100 percent, which leaves room for two at once.
const PEAK: f32 = 0.4;

/// One tone: when it starts and how long it rings, in seconds, and its pitch
/// in Hz.
struct Tone {
   at:    f32,
   rings: f32,
   pitch: f32,
}

const fn tone(at: f32, rings: f32, pitch: f32) -> Tone {
   Tone { at, rings, pitch }
}

const CHIME: &[Tone] = &[tone(0.0, 0.5, 659.3), tone(0.12, 0.7, 987.8)];
const BELL: &[Tone] = &[tone(0.0, 1.1, 880.0), tone(0.0, 0.6, 2217.5)];
const POP: &[Tone] = &[tone(0.0, 0.09, 523.3), tone(0.07, 0.14, 784.0)];
const FANFARE: &[Tone] = &[
   tone(0.0, 0.25, 523.3),
   tone(0.11, 0.25, 659.3),
   tone(0.22, 0.25, 784.0),
   tone(0.33, 0.8, 1046.5),
];

const fn tones(sound: Sound) -> &'static [Tone] {
   match sound {
      Sound::Chime => CHIME,
      Sound::Bell => BELL,
      Sound::Pop => POP,
      Sound::Fanfare => FANFARE,
   }
}

/// `sound` at `percent` of full volume, as a 16-bit mono WAV file.
#[expect(
   clippy::cast_possible_truncation,
   clippy::cast_precision_loss,
   clippy::cast_sign_loss,
   reason = "a second or so of samples, each clamped to an i16"
)]
fn wav(sound: Sound, percent: u8) -> Vec<u8> {
   let tones = tones(sound);
   let rate = RATE as f32;
   let long = tones
      .iter()
      .map(|tone| tone.at + tone.rings)
      .fold(0.0, f32::max);
   let count = (long * rate) as u32;
   let data = count * 2;
   let volume = PEAK * f32::from(percent.min(100)) / 100.0;

   let mut file = Vec::with_capacity(44 + data as usize);
   file.extend_from_slice(b"RIFF");
   file.extend_from_slice(&(36 + data).to_le_bytes());
   file.extend_from_slice(b"WAVEfmt ");
   file.extend_from_slice(&16_u32.to_le_bytes());
   file.extend_from_slice(&1_u16.to_le_bytes());
   file.extend_from_slice(&1_u16.to_le_bytes());
   file.extend_from_slice(&RATE.to_le_bytes());
   file.extend_from_slice(&(RATE * 2).to_le_bytes());
   file.extend_from_slice(&2_u16.to_le_bytes());
   file.extend_from_slice(&16_u16.to_le_bytes());
   file.extend_from_slice(b"data");
   file.extend_from_slice(&data.to_le_bytes());
   for index in 0..count {
      let now = index as f32 / rate;
      let level = tones
         .iter()
         .filter(|tone| (tone.at..tone.at + tone.rings).contains(&now))
         .map(|tone| {
            let since = now - tone.at;
            // Starting or ending a tone at full swing clicks.
            let rise = (since / 0.005).min(1.0);
            let left = 1.0 - since / tone.rings;
            (TAU * tone.pitch * since).sin() * rise * left * left
         })
         .sum::<f32>();
      let sample = (level * volume).clamp(-1.0, 1.0) * f32::from(i16::MAX);
      file.extend_from_slice(&(sample as i16).to_le_bytes());
   }
   file
}

/// The sounds made so far. They are never freed, since Windows reads one for
/// as long as it plays.
static MADE: Mutex<BTreeMap<(&'static str, u8), &'static [u8]>> = Mutex::new(BTreeMap::new());
static PLAYING: AtomicBool = AtomicBool::new(false);

/// Starts `sound` in place of the one still playing, and says whether Windows
/// took it.
pub fn play(sound: Sound, percent: u8) -> bool {
   let percent = crate::sound_volume::scaled(percent);
   if percent == 0 {
      return true;
   }
   let file = *MADE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .entry((sound.name(), percent))
      .or_insert_with(|| Vec::leak(wav(sound, percent)));
   let played = os::play(Some(file));
   PLAYING.store(played, Ordering::Release);
   played
}

/// Cuts off the sound last played, when there was one.
pub fn stop() {
   if PLAYING.swap(false, Ordering::AcqRel) {
      os::play(None);
   }
}

#[cfg(windows)]
mod os {
   use std::{
      ffi::c_void,
      ptr,
   };

   const ASYNC: u32 = 0x1;
   const NO_DEFAULT: u32 = 0x2;
   const MEMORY: u32 = 0x4;

   #[link(name = "winmm")]
   unsafe extern "system" {
      fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
   }

   pub fn play(file: Option<&'static [u8]>) -> bool {
      let (sound, flags) = file.map_or((ptr::null(), 0), |file| {
         (file.as_ptr().cast(), ASYNC | NO_DEFAULT | MEMORY)
      });
      // SAFETY: with `MEMORY` the pointer is to a whole WAV file, which is
      // never freed, and null stops what plays.
      unsafe { PlaySoundW(sound, ptr::null_mut(), flags) != 0 }
   }
}

#[cfg(not(windows))]
mod os {
   pub const fn play(_file: Option<&'static [u8]>) -> bool {
      false
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   fn samples(file: &[u8]) -> Vec<i16> {
      file[44..]
         .as_chunks()
         .0
         .iter()
         .map(|pair| i16::from_le_bytes(*pair))
         .collect()
   }

   #[test]
   fn a_file_says_how_long_it_is() {
      for sound in Sound::ALL {
         let file = wav(sound, 100);
         let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
         assert_eq!(word(4) as usize, file.len() - 8);
         assert_eq!(word(40) as usize, file.len() - 44);
      }
   }

   #[test]
   fn a_sound_is_heard_and_starts_and_ends_quiet() {
      for sound in Sound::ALL {
         let samples = samples(&wav(sound, 100));
         let loudest = samples.iter().map(|sample| sample.unsigned_abs()).max();
         assert!(loudest.is_some_and(|peak| (5_000..i16::MAX as u16).contains(&peak)));
         assert!(samples[0].unsigned_abs() < 100);
         assert!(samples[samples.len() - 1].unsigned_abs() < 100);
      }
   }

   #[test]
   fn half_the_volume_is_half_as_loud() {
      let loudest = |percent| {
         samples(&wav(Sound::Bell, percent))
            .into_iter()
            .max()
            .map(i32::from)
      };
      let (full, half) = (loudest(100).unwrap(), loudest(50).unwrap());
      assert!((full - half * 2).abs() <= 2);
   }
}
