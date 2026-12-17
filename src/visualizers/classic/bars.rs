use crate::containers::BoundedQueue;
use crate::containers::Wrap;
use crate::data::FFT_SIZE as DCT_SIZE;
use crate::graphics::{P2, Pixel};
use crate::math::Dct;
use crate::math::{self, Cplx, interpolate::linearf};
use crate::visualizers::{Visualizer, VisualizerArgs};

const MAX_BARS: usize = 144;
const MAX_BARS1: usize = MAX_BARS + 1;

pub struct Bars {
    pub samples: BoundedQueue<Cplx>,
    pub data: [f32; MAX_BARS + 1],
    pub dct: Dct<f32>,
}

pub struct BarsCircle {
    pub samples: BoundedQueue<Cplx>,
    pub data: [f32; MAX_BARS + 1],
    pub dct: Dct<f32>,
}

fn prepare(
    stream: &mut crate::AudioBuffer,
    bar_num: usize,
    data: &mut [f32],
    dct: &mut Dct<f32>,
    samples: &mut BoundedQueue<Cplx>,
) {
    let bar_num = bar_num + 1;

    let bnf = bar_num as f32;

    stream.get_new(samples);

    let mut data_c = [0.0; DCT_SIZE];
    for (n, d) in data_c.iter_mut().enumerate() {
        let Some(smp) = samples.get_wrapped(n) else {
            break;
        };
        *d = smp.0 + smp.1;
    }

    dct.exec(&mut data_c);

    let norm: f32 = 1.0 / DCT_SIZE as f32;

    let mut data_f = [0f32; MAX_BARS1];
    data_f
        .iter_mut()
        .take(bar_num)
        .zip(data_c.iter())
        .enumerate()
        .for_each(|(i, (smp, _in))| {
            let scl = ((i + 1) as f32).log2();

            *smp = _in.abs() * scl * norm;
        });

    crate::audio::limiter(&mut data_f[..bar_num], 0.0, 0.95, |x| x);

    let bnf = 1.0 / bnf;

    data.iter_mut()
        .zip(data_f.iter())
        .take(bar_num)
        .enumerate()
        .for_each(|(i, (w, r))| {
            let i_ = (i + 1) as f32 * bnf;
            let accel = 0.95 + 0.025 * i_;
            *w = math::interpolate::decay(*w, *r, accel);
        });
}

impl Visualizer for Bars {
    fn name(&self) -> &'static str {
        "Bars"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        use crate::math::{fast::cubed_sqrt, interpolate::smooth_step};

        let VisualizerArgs { pix, stream, .. } = args;

        let bar_num = (pix.logical_width() / 2).min(MAX_BARS);
        let bnf = bar_num as f32;
        let bnf_recip = 1.0 / bnf;

        prepare(
            stream,
            bar_num,
            &mut self.data,
            &mut self.dct,
            &mut self.samples,
        );

        pix.clear();
        let size = pix.logical_sizeu();
        let sizef = Cplx(pix.logical_width() as f32, pix.logical_height() as f32);

        let mut iter: f32 = 0.4;

        let mut prev_index = 0;
        let mut smoothed_smp = 0f32;

        loop {
            let i_ = iter * bnf_recip;
            let idxf = iter;

            iter += i_;

            let idx = idxf as usize;

            let t = idxf.fract();

            smoothed_smp = smoothed_smp.max(cubed_sqrt(smooth_step(
                self.data[idx],
                self.data[(idx + 1).min(bar_num)],
                t,
            )));

            if prev_index == idx {
                continue;
            }

            prev_index = idx;

            let idx = idx - 1;

            let bar = smoothed_smp * sizef.1;

            let bar = (bar as usize).clamp(1, pix.logical_height());

            let fade = (128.0
                + stream
                    .peek_latest()
                    .get_wrapped(idx * 3 / 2)
                    .cloned()
                    .unwrap_or_default()
                    .0
                    * 256.0) as u8;
            let peak = (bar * 255 / pix.logical_height()) as u8;
            let _red = (fade.wrapping_mul(2) / 3).saturating_add(128).max(peak);

            pix.color(u32::from_be_bytes([0xFF, 0xFF, (fade).max(peak), 0]));
            pix.rect(
                P2(
                    (size.0 * idx / bar_num) as i32,
                    (size.1 - bar.min(size.1 - 1)) as i32,
                ),
                2,
                bar,
            );

            smoothed_smp = 0.0;

            if idx + 1 == bar_num {
                break;
            }
        }
    }
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            samples: BoundedQueue::new_empty(DCT_SIZE),
            data: [0.0; _],
            dct: Dct::new(DCT_SIZE),
        }
    }
}

impl Default for BarsCircle {
    fn default() -> Self {
        Self {
            samples: BoundedQueue::new_empty(DCT_SIZE),
            data: [0.0; _],
            dct: Dct::new(DCT_SIZE),
        }
    }
}

impl Visualizer for BarsCircle {
    fn name(&self) -> &'static str {
        "Bars Cicle"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = args;

        let size = pix.logical_height().min(pix.logical_width()) as i32;
        let sizef = size as f32;

        let bar_num = pix.sizel().isqrt().min(MAX_BARS);
        let bnf = bar_num as f32;
        let bnf_recip = 1.0 / bnf;

        let wh = pix.logical_width() as i32 / 2;
        let hh = pix.logical_height() as i32 / 2;

        prepare(
            stream,
            bar_num,
            &mut self.data,
            &mut self.dct,
            &mut self.samples,
        );

        pix.clear();

        const FFT_WINDOW: f32 = (DCT_SIZE >> 6) as f32 * 1.5;

        for i in 0..bar_num {
            let i_ = i as f32 * bnf_recip;

            let idxf = i_ * FFT_WINDOW;
            let t = idxf.fract();
            let i_next = i + 1;

            let angle = math::cos_sin(i_);

            let bar = linearf(self.data[i], self.data[i_next], t) * sizef;
            let bar = bar * 0.7;

            let p1 = P2(
                wh + (sizef * angle.0) as i32 / 2,
                hh + (sizef * angle.1) as i32 / 2,
            );
            let p2 = P2(
                wh + ((sizef - bar) * angle.0) as i32 / 2,
                hh + ((sizef - bar) * angle.1) as i32 / 2,
            );

            let pulse = (stream
                .peek_latest()
                .get_wrapped(i * 3 / 2)
                .cloned()
                .unwrap_or_default()
                .0
                * 32768.0) as u8;
            let peak = (bar as i32 * 255 / size).min(255) as u8;

            let r: u8 = 0;
            let g: u8 = peak.saturating_add(pulse >> 1);
            let b: u8 = 0xFF;
            let c = u32::compose([0xFF, r, g, b]);

            pix.color(c);
            pix.line(p1, p2);
        }
    }
}
