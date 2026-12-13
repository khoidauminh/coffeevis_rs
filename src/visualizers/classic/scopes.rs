#![allow(warnings)]

use std::collections::{VecDeque};

use arrayvec::ArrayVec;

use crate::graphics::{Pixel};

use crate::audio::MovingAverage;

use crate::graphics::P2;
use crate::math::interpolate::{linearf, linearfc};
use crate::visualizers::misc::crt_patch::CrtPatch;
use crate::visualizers::{Visualizer, VisualizerArgs};

use crate::math::Cplx;

pub const INCREMENT: usize = 2;
pub const DEFAULT_WAV_WIN: usize = 64 * INCREMENT;
pub const PHASE_OFFSET: usize = crate::data::SAMPLE_RATE / 50 / 4;
pub const CROSS_COL: u32 = 0xFF_44_44_44;
const SMOOTH_SIZE: usize = 7;

fn to_color(s: i32, size: i32) -> u8 {
    (s.abs() * 256 / size).min(255) as u8
}

#[derive(Default)]
pub struct Vectorscope {
    cross: bool,
}

impl Visualizer for Vectorscope {
    fn name(&self) -> &'static str {
        "Vectorscope"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = args;

        let size = pix.logical_height().min(pix.logical_width()) as i32;
        let sizei = size;
        let scale = size as f32 * 0.5;

        let P2(width, height) = pix.logical_size();

        let width_top_h = width >> 1;
        let height_top_h = height >> 1;

        let mut di: usize = 0;

        pix.clear();

        let mut smoothed_sample = MovingAverage::<Cplx, SMOOTH_SIZE>::init();

        let latest = stream.peek_latest();

        let get_cplx = |di: usize| {
            Cplx::new(latest[di % latest.len()].0, latest[(di + PHASE_OFFSET) % latest.len()].1) * 0.85
        };

        for _ in 0..SMOOTH_SIZE {
            let sample = get_cplx(di);
            _ = smoothed_sample.update(sample);
            di += INCREMENT;
        }

        while di < DEFAULT_WAV_WIN {
            let sample = get_cplx(di);

            let sample = smoothed_sample.update(sample);

            let x = (sample.0 * scale) as i32;
            let y = (sample.1 * scale) as i32;
            let amp = (x.abs() + y.abs()) * 3 / 2;

            pix.color(u32::from_be_bytes([255, to_color(amp, sizei), 255, 64]));
            pix.mixerd();
            pix.plot(P2(x + width_top_h, y + height_top_h));

            di += INCREMENT;
        }

        self.draw_cross(pix);
    }
}

impl Vectorscope {
    pub fn draw_cross(&mut self, pix: &mut crate::graphics::Painter) {
        let P2(width, height) = pix.logical_size();

        pix.color(CROSS_COL);
        pix.mixer(u32::over);

        if self.cross {
            pix.rect(
                P2(width / 2, height / 10),
                1,
                (height - height / 5 + 1) as usize,
            );
        } else {
            pix.rect(
                P2(width / 10, height / 2),
                (width - width / 5 + 1) as usize,
                1,
            );
        }

        self.cross ^= true;
    }
}

const BUFFER_SIZE: usize = 1024;
const PADDING: usize = BUFFER_SIZE;
const START: usize = BUFFER_SIZE / 2;
const PRESMOOTH: usize = BUFFER_SIZE / 16;
const LOWPASS_FACTOR: f32 = 0.01;
const SHIFTBACK: usize = 50;
const STORESIZE: usize = 6;

const CACHE_BUFFER_SIZE: usize = BUFFER_SIZE * 2;
const TRIGGER_T_POSITIVE: f32 = 0.02;
const TRIGGER_T_NEGATIVE: f32 = -0.02;

pub struct Oscilloscope {
    trigger_point: usize,
    cache: VecDeque<Cplx>,
    crt: CrtPatch,
}

impl Oscilloscope {
    pub fn new() -> Self {
        Self {
            trigger_point: 0,
            cache: VecDeque::from(vec![Cplx::zero(); CACHE_BUFFER_SIZE]),
            crt: CrtPatch::default(),
        }
    }
}

impl Oscilloscope {
    fn find_crossing_point(&self) -> Option<usize> {
        let mut iter = self.cache.iter().enumerate();
        let mut is_positive = true;
        let mut zeros = arrayvec::ArrayVec::<usize, 4>::new();
        let mut smoothed = 0.0f32;
        let mut smoothed_old_1 = 0.032; 
        let mut smoothed_old_2 = 0.0f32;

        for (_, smp) in iter.by_ref().take(START) {
            smoothed = linearf(smoothed, smp.mid(), LOWPASS_FACTOR);
        }

        for (i, smp) in iter {
            if zeros.is_full() {
                break;
            }

            smoothed = linearf(smoothed, smp.mid(), LOWPASS_FACTOR);
            // if is_positive {
            //     if mid <= TRIGGER_T_NEGATIVE {
            //         zeros.push(i);
            //     }
            // } else {
            //     if mid >= TRIGGER_T_POSITIVE {
            //         is_positive = true;
            //         zeros.push(i);
            //     }
            // }

            if smoothed_old_2 >= 0.0 && smoothed < 0.0 {
                zeros.push(i);
            }

            smoothed_old_2 = smoothed_old_1;
            smoothed_old_1 = smoothed;
        }

        zeros.last().copied()
    }

    fn perform_2(&mut self, mut args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = &mut args;
        stream.get_new(&mut self.cache);

        self.cache.retain_back(CACHE_BUFFER_SIZE);
        
        self.trigger_point = self.find_crossing_point().unwrap_or(0);

        let size = pix.logical_size();

        let center = size.1 as f32 * 0.5;
        let scale = center * 0.7;
        let w = size.0.max(1) as usize;

        let index_scale = BUFFER_SIZE as f32 / w as f32;

        let samplexperpixel = (BUFFER_SIZE + w) / w;
        let samplewindow = samplexperpixel * size.0 as usize;
        let samplewindowmiddle = samplewindow / 2;

        pix.clear();

        for x in (0..size.0 as usize) { 
            let iend = {
                let xscaled = (x as f32 * index_scale) as usize;
                self.trigger_point + xscaled
            };
            let istart = iend.saturating_sub(samplexperpixel);

            let mut lmin = 100.0f32;
            let mut lmax = -100.0f32;
            let mut rmin = 100.0f32;
            let mut rmax = -100.0f32;

            for smp in self.cache.iter().take(iend).skip(istart) {
                let l = smp.0;
                let r = smp.1;

                lmin = lmin.min(l);
                lmax = lmax.max(l);

                rmin = rmin.min(r);
                rmax = rmax.max(r);
            }

            lmin = lmin * scale + center;
            lmax = lmax * scale + center;

            rmin = rmin * scale + center;
            rmax = rmax * scale + center;

            pix.mixer(u32::or);
            pix.color(u32::compose([255, 0, 55, 255]));
            pix.rect(P2(x as i32, lmin as i32), 1, (lmax - lmin) as usize);
            pix.color(u32::compose([255, 0, 255, 55]));
            pix.rect(P2(x as i32, rmin as i32), 1, (rmax - rmin) as usize);
        }

        self.crt.perform(args);
    }

    fn perform_1(&mut self, mut args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = &mut args;

        // let mut buffer = vec![Cplx::zero(); BUFFER_SIZE + PADDING];
        self.cache.retain_back(CACHE_BUFFER_SIZE);
        stream.get_new(&mut self.cache);

        let mut indices = ArrayVec::<usize, STORESIZE>::new();
        let mut smp1 = Cplx::zero();
        let mut smp2 = Cplx::zero();
        let mut smp3 = Cplx::zero();

        for &smp in self.cache.iter().take(START).skip(START - PRESMOOTH) {
            smp3 = linearfc(smp3, smp, LOWPASS_FACTOR);
            smp1 = smp2;
            smp2 = smp3;
        }

        indices.push(START);
        for (i, &smp) in self.cache.iter().enumerate().skip(START).take(PADDING) {
            if smp1.0 >= 0.0 && smp3.0 < 0.0 {
                indices.push(i);
            }

            if indices.is_full() {
                break;
            }

            smp3 = linearfc(smp3, smp, LOWPASS_FACTOR);
            smp1 = smp2;
            smp2 = smp3;
        }

        let size = pix.logical_size();

        let center = size.1 as f32 * 0.5;
        let scale = center * 0.7;
        let w = size.0.max(1) as usize;

        let index_scale = BUFFER_SIZE as f32 / w as f32;

        let samplexperpixel = (BUFFER_SIZE + w) / w;
        let samplewindow = samplexperpixel * size.0 as usize;
        let samplewindowmiddle = samplewindow / 2;

        let indexstart = indices
            .last()
            .unwrap()
            .saturating_sub(samplewindowmiddle + SHIFTBACK);

        pix.clear();

        for x in 0..size.0 as usize {
            let istart = (x as f32 * index_scale) as usize + indexstart;
            let iend = istart + samplexperpixel;

            let mut lmin = 100.0f32;
            let mut lmax = -100.0f32;
            let mut rmin = 100.0f32;
            let mut rmax = -100.0f32;

            for smp in self.cache.iter().take(iend).skip(istart) {
                let l = smp.0;
                let r = smp.1;

                lmin = lmin.min(l);
                lmax = lmax.max(l);

                rmin = rmin.min(r);
                rmax = rmax.max(r);
            }

            lmin = lmin * scale + center;
            lmax = lmax * scale + center;

            rmin = rmin * scale + center;
            rmax = rmax * scale + center;

            pix.mixer(u32::or);
            pix.color(u32::compose([255, 0, 55, 255]));
            pix.rect(P2(x as i32, lmin as i32), 1, (lmax - lmin) as usize);
            pix.color(u32::compose([255, 0, 255, 55]));
            pix.rect(P2(x as i32, rmin as i32), 1, (rmax - rmin) as usize);
        }

        self.crt.perform(args);
    }
}

impl Visualizer for Oscilloscope {
    fn name(&self) -> &'static str {
        "Oscilloscope"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        self.perform_1(args);
    }
}
