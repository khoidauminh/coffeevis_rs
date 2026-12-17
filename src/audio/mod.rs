use cpal::Device;
use cpal::traits::{DeviceTrait, HostTrait};

pub mod audio_buffer;
pub(crate) use audio_buffer::AudioBuffer;

use std::cell::Cell;
use std::ops::*;
use std::sync::{Mutex, MutexGuard};

pub(crate) fn get_buf<'a>() -> MutexGuard<'a, AudioBuffer> {
    static BUFFER: Mutex<AudioBuffer> = Mutex::new(AudioBuffer::new());
    BUFFER.lock().unwrap()
}

#[cfg(target_os = "linux")]
pub fn get_device_linux() -> Device {
    cpal::default_host()
        .default_input_device()
        .expect("No input device available")
}

#[cfg(target_os = "windows")]
pub fn get_device_windows() -> Device {
    return cpal::default_host().default_output_device().unwrap();
}

pub fn get_source() -> cpal::Stream {
    #[cfg(target_os = "linux")]
    let device = get_device_linux();

    #[cfg(target_os = "windows")]
    let device = get_device_windows();

    let config: cpal::StreamConfig = device
        .default_output_config()
        .expect("error while querying configs")
        .config();

    crate::data::log::info!(
        "Using {}",
        device
            .description()
            .as_ref()
            .map(|v| v.name())
            .unwrap_or("<Unknown device>")
    );

    let mut buf = get_buf();
    buf.post_init();
    buf.set_sample_rate(config.sample_rate as usize);

    device
        .build_input_stream(
            config,
            |data: &[f32], _| get_buf().read_from_input(data),
            |_| {},
            None,
        )
        .unwrap()
}

pub fn limiter<T>(a: &mut [T], lo: f32, hi: f32, flat: fn(T) -> f32)
where
    T: Mul<f32, Output = T> + Copy,
{
    const DEFAULT_SMOOTHING: usize = 10;
    const DEFAULT_DELAY: usize = DEFAULT_SMOOTHING - 1;

    let l = a.len();
    let delay = l.min(DEFAULT_DELAY);
    let overshoot_bound = l - delay;

    let mut mave = crate::containers::MovingAverage::<_, DEFAULT_SMOOTHING>::init();
    let mut mmax = crate::containers::MovingMaximum::<_, DEFAULT_SMOOTHING>::init();

    let scaled = |smp: f32| {
        if smp > hi {
            hi / smp
        } else if smp < lo {
            lo / smp.max(0.001)
        } else {
            1.0
        }
    };

    let mut run = |s: f32| mave.update(mmax.update(s));

    for s in &a[..delay] {
        run(flat(*s));
    }

    // Allows simultaneous read and write on slice.
    let cells = Cell::from_mut(a).as_slice_of_cells();
    for (s1, s2) in cells[..overshoot_bound].iter().zip(cells[delay..].iter()) {
        s1.update(|s| s * scaled(run(flat(s2.get()))));
    }

    for s in &mut a[overshoot_bound..] {
        *s = *s * scaled(run(0.0));
    }
}
