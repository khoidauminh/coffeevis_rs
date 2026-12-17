use std::cell::RefCell;

use crate::{
    audio::AudioBuffer,
    containers::Wrap,
    data::{DEFAULT_SIZE_WIN, Program},
    graphics::{Argb, P2, Painter, Pixel},
    math::{
        Cplx,
        interpolate::linearf,
        rng::{random_float, random_int},
    },
    visualizers::{Visualizer, VisualizerArgs},
};

#[derive(Copy, Clone)]
struct RainDrop {
    color: u32,
    length: u16,
    bound_width: u16,
    bound_height: u16,
    position: Cplx,
    fall_amount: f32,
}

struct Thunder {
    segments: Vec<P2>,
    fade: u8,
}

impl Thunder {
    const SPREAD_WIDTH: u32 = 5;
    const MAX_HEIGHT: u32 = 5;

    const DX_MAP: &[i32] = &[-1, -1, -1, -1, 0, 1, 1, 2];
    const DY_MAP: &[i32] = &[0, 1, 1, 1, 2, 5];

    pub fn generate(seed: u32, canvas_width: i32, canvas_height: i32) -> Self {
        use crate::math::rng::FastU32;

        let mut rng = FastU32::new(seed);

        let mut location = P2(random_int(canvas_width as u32) as i32, 0);

        let segs = (0..canvas_height)
            .map(|i| {
                let ix = rng.next() as usize % Self::DX_MAP.len();
                let iy = rng.next() as usize % Self::DY_MAP.len();

                let dx = Self::DX_MAP[ix];
                let dy = Self::DY_MAP[iy];

                location.0 += dx;
                location.1 += dy;

                location
            })
            .collect();

        Self {
            segments: segs,
            fade: 255,
        }
    }

    pub fn draw(&self, canvas: &mut Painter) {
        if self.fade == 0 {
            return;
        }

        self.segments.windows(2).for_each(|pair| {
            let p1 = pair[0];
            let p2 = pair[1];

            canvas.color(0xFF_FF_FF_FF.set_alpha(self.fade));
            canvas.mixer(u32::add);
            canvas.line(p1, p2);
        });
    }

    pub fn fade(&mut self) {
        self.fade = self.fade.saturating_sub(10);
    }
}

impl RainDrop {
    pub const fn new(color: u32, length: u16, fall: f32, size: P2) -> Self {
        Self {
            color,
            length,
            bound_width: size.0 as u16,
            bound_height: size.1 as u16 + length,
            position: Cplx(0.0, f32::MAX),
            fall_amount: fall,
        }
    }

    pub fn randomize_start(&mut self) {
        let wf = self.bound_width as f32;
        let hf = self.bound_height as f32;
        let r = random_float(wf);
        self.position.0 = r;
        self.fall_amount = 0.5 + random_int(128) as f32 * 0.02;
        self.position.1 = -hf - random_float(hf);
    }

    pub fn set_bound(&mut self, size: P2) {
        self.bound_width = size.0 as u16;
        self.bound_height = size.1 as u16;
    }

    pub fn is_bounds_match(&self, size: P2) -> bool {
        self.bound_width == size.0 as u16 && self.bound_height == size.1 as u16
    }

    pub fn fall(&mut self, factor: f32) -> bool {
        self.position.1 += self.fall_amount * factor;

        (self.position.1 as u16) < self.bound_height
    }

    pub fn draw(&mut self, canvas: &mut Painter) {
        let _w = canvas.logical_width();
        let _h = canvas.logical_height();

        let mut current_length = self.length;

        if self.position.0 as usize >= _w {
            return;
        }

        let mut p = self.position.to_p2();

        while current_length > 0 && p.1 >= 0 {
            let fade = current_length * 255 / self.length;
            let fade = fade as u8;
            canvas.color(self.color.set_alpha(fade));
            canvas.mixerm();
            canvas.plot(p);
            p.1 -= 1;
            current_length -= 1;
        }
    }
}

const NUM_OF_DROPS: usize = 64;

const DEFAULT_BOUND: P2 = P2(DEFAULT_SIZE_WIN as i32, DEFAULT_SIZE_WIN as i32);

pub struct Rain {
    listdrops: [RainDrop; NUM_OF_DROPS],
    thunder: Thunder,
    oldvolume: f32,
}

impl Default for Rain {
    fn default() -> Self {
        Self {
            listdrops: [RainDrop::new(0xFF_FF_FF_FF, 8, 0.2, DEFAULT_BOUND); NUM_OF_DROPS],
            thunder: Thunder::generate(0, 1, 0),
            oldvolume: 0.0,
        }
    }
}

impl Visualizer for Rain {
    fn name(&self) -> &'static str {
        "Rain"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = args;

        let mut new_volume: f32 = 0.0;
        {
            let mut y: f32 = stream
                .peek_latest()
                .first()
                .cloned()
                .unwrap_or_default()
                .max();

            for i in 1..200 {
                y = y + 0.25
                    * (stream
                        .peek_latest()
                        .get_wrapped(i)
                        .cloned()
                        .unwrap_or_default()
                        .max()
                        - y);
                new_volume += y;
            }
        }

        let (vol1, vol2) = {
            let vol1 = self.oldvolume;
            self.oldvolume = linearf(self.oldvolume, new_volume, 0.2);
            (vol1, self.oldvolume)
        };

        let voldiff = vol2 - vol1;

        let blue = 0.7 - vol2 * 0.005;

        let rain_vel = (150.0 - vol2).max(0.0);

        pix.color(u32::from_be_bytes([
            0xFF,
            0,
            (119.0 * blue) as u8,
            (255.0 * blue) as u8,
        ]));
        pix.fill();

        let size = pix.logical_size();

        for drop in self.listdrops.iter_mut() {
            let size = pix.logical_size();

            if !drop.is_bounds_match(size) {
                drop.set_bound(size);
                drop.randomize_start();
            }

            drop.draw(pix);

            let p = drop.fall(rain_vel * 0.01);
            if !p {
                drop.randomize_start();
            }
        }

        if voldiff >= 6.7 {
            self.thunder = Thunder::generate(
                random_int(1000),
                pix.logical_width() as i32,
                pix.logical_width() as i32,
            )
        }

        self.thunder.draw(pix);
        self.thunder.fade();
    }
}
