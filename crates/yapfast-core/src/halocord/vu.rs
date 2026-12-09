//! HaloCord's Voice VU meters: how loud each person in a Discord call is as
//! the call hears them, before their volume is applied, so a bar beside their
//! name moves with their voice. The old web plugin read the same frames
//! through WebAudio or a native bridge; here they are the mix's own.
//!
//! The work happens on the call's 20 ms thread, in `Hearing::tick`, and the
//! window only reads what it left, drawing itself again on the bar's timer.

use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

/// How quietly a voice may come in and still move its bar, in dBFS, unless
/// the plugin's floor says otherwise.
pub const FLOOR_DB: f32 = -60.0;
/// How much of a bar's level is left each 20 ms frame as it falls, as the
/// guards' meters fall.
const FALL: f32 = 0.86;
/// Under this a bar is empty, and the person is forgotten.
const EMPTY: f32 = 0.001;

static ON: AtomicBool = AtomicBool::new(false);
static FLOOR: AtomicU32 = AtomicU32::new(FLOOR_BITS);

/// The bit pattern of [`FLOOR_DB`], which `AtomicU32` can hold before the
/// first setting arrives.
const FLOOR_BITS: u32 = 0xC26C_0000;

/// One person's bar: what each ear hears of their frame, nothing to full.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub left: f32,
    pub right: f32,
}

impl Levels {
    /// The louder of the two ears.
    pub fn most(self) -> f32 {
        self.left.max(self.right)
    }
}

static LEVELS: LazyLock<Mutex<HashMap<u64, Levels>>> = LazyLock::new(Mutex::default);

/// This account's own microphone level, as the call's capture last heard it,
/// eased so the bar falls rather than flickers. It is set by the capture
/// threads, whether the microphone sends flat or through Yapfast's own
/// processing, and it's the same on both sides since a microphone is one.
static SELF: AtomicU32 = AtomicU32::new(0);

/// Turns the meters on at `floor_db` down to nothing, or off for `None`,
/// which forgets everyone.
pub fn set(on: bool, floor_db: Option<f32>) {
    ON.store(on, Ordering::Relaxed);
    FLOOR.store(
        floor_db.unwrap_or(FLOOR_DB).clamp(-90.0, -10.0).to_bits(),
        Ordering::Relaxed,
    );
    if !on {
        clear();
    }
}

/// Whether the meters are on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The quietest level a bar shows, in dBFS.
pub fn floor() -> f32 {
    f32::from_bits(FLOOR.load(Ordering::Relaxed))
}

/// Forgets everyone: a new call starts with empty bars.
pub fn clear() {
    LEVELS.lock().unwrap().clear();
    SELF.store(0, Ordering::Relaxed);
}

/// One person's bars, or nothing while they're silent.
pub fn levels(user: u64) -> Levels {
    if !on() {
        return Levels::default();
    }
    LEVELS
        .lock()
        .unwrap()
        .get(&user)
        .copied()
        .unwrap_or_default()
}

/// This account's own microphone level, both sides alike.
pub fn self_levels() -> Levels {
    if !on() {
        return Levels::default();
    }
    let level = f32::from_bits(SELF.load(Ordering::Relaxed)).clamp(0.0, 1.0);
    Levels {
        left: level,
        right: level,
    }
}

/// How much of the self bar's level is left between 10 ms blocks as it
/// falls, about as slowly as the others' 20 ms bars.
const SELF_FALL: f32 = 0.93;

/// Notes this account's own microphone at `db`, as the capture heard it just
/// now. Called from the microphone's thread, so it does nothing while the
/// plugin is off.
pub fn set_self(db: f32) {
    if !on() {
        return;
    }
    let floor = floor();
    let level = ((db - floor) / -floor).clamp(0.0, 1.0);
    let was = f32::from_bits(SELF.load(Ordering::Relaxed));
    SELF.store(level.max(was * SELF_FALL).to_bits(), Ordering::Relaxed);
}

/// Looks at everyone's 20 ms of interleaved stereo, as the call heard it.
/// A person missing from `voices` counts as silent and their bar falls.
pub fn tick(voices: &[(u64, &[i16])]) {
    if !on() {
        return;
    }
    let floor = floor();
    let mut levels = LEVELS.lock().unwrap();
    for level in levels.values_mut() {
        level.left *= FALL;
        level.right *= FALL;
    }
    for (user, samples) in voices {
        let heard = heard(samples, floor);
        let level = levels.entry(*user).or_default();
        level.left = level.left.max(heard.left);
        level.right = level.right.max(heard.right);
    }
    levels.retain(|_, level| level.most() > EMPTY);
}

/// A frame's level on each side, with `floor` in dBFS as nothing and full
/// scale as one.
fn heard(samples: &[i16], floor: f32) -> Levels {
    let mut power = [0f32; 2];
    let mut frames = 0u32;
    for pair in samples.as_chunks::<2>().0 {
        for (side, sample) in power.iter_mut().zip(pair) {
            let sample = f32::from(*sample) / 32768.0;
            *side += sample * sample;
        }
        frames += 1;
    }
    if frames == 0 {
        return Levels::default();
    }
    let scale = |power: f32| {
        let db = 10.0 * (power / frames as f32).max(1e-12).log10();
        ((db - floor) / -floor).clamp(0.0, 1.0)
    };
    Levels {
        left: scale(power[0]),
        right: scale(power[1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The meters are global, so the tests here take turns.
    static TURNS: Mutex<()> = Mutex::new(());

    fn tone(sample: i16) -> Vec<i16> {
        [sample, sample].repeat(480)
    }

    #[test]
    fn full_scale_is_one_and_the_floor_is_nothing() {
        let full = heard(&tone(i16::MAX), FLOOR_DB);
        assert!((full.left - 1.0).abs() < 0.01, "{full:?}");
        let quiet = heard(&tone(33), FLOOR_DB);
        assert!(quiet.left < 0.01, "about -60 dB: {quiet:?}");
    }

    #[test]
    fn a_bar_falls_when_its_person_goes_quiet_and_a_side_stays_apart() {
        let _alone = TURNS.lock().unwrap_or_else(|held| held.into_inner());
        set(true, None);
        clear();
        let loud = tone(16000);
        let panned: Vec<i16> = loud.chunks(2).flat_map(|pair| [pair[0], 0]).collect();
        for _ in 0..10 {
            tick(&[(7001, &loud), (7002, &panned)]);
        }
        let centre = levels(7001);
        assert!(centre.left > 0.6 && centre.right > 0.6, "{centre:?}");
        let left = levels(7002);
        assert!(left.left > 0.6 && left.right == 0.0, "{left:?}");
        for _ in 0..60 {
            tick(&[]);
        }
        assert_eq!(levels(7001), Levels::default(), "fallen and forgotten");
        set(false, None);
        assert!(!on());
    }

    #[test]
    fn the_self_bar_reads_the_microphone_and_falls_between_blocks() {
        let _alone = TURNS.lock().unwrap_or_else(|held| held.into_inner());
        set(true, None);
        clear();
        assert_eq!(self_levels(), Levels::default());
        set_self(-6.0);
        let heard = self_levels();
        assert!(heard.left > 0.8 && heard.left == heard.right, "{heard:?}");
        for _ in 0..10 {
            set_self(-100.0);
        }
        assert!(self_levels().left < 0.7, "{:?}", self_levels());
        clear();
        assert_eq!(self_levels(), Levels::default());
        set(false, None);
    }
}
