use crate::{
    containers::{BoundedQueue, Wrap},
    graphics::P2,
    math::Cplx,
    visualizers::{Visualizer, VisualizerArgs},
};

pub struct Wave {
    samples: BoundedQueue<Cplx>,
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            samples: BoundedQueue::new_empty(1024),
        }
    }
}

impl Visualizer for Wave {
    fn name(&self) -> &'static str {
        "Wave"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = args;

        stream.get_new(&mut self.samples);

        let (width, height) = pix.logical_sizeu();

        for x in 0..width {
            let i = self.samples.len() * x / width;
            let Some(smp) = self.samples.get_wrapped(i) else {
                break;
            };

            let r: u8 = (smp.0 * 144.0 + 128.0) as u8;
            let b: u8 = (smp.1 * 144.0 + 128.0) as u8;
            let g: u8 = ((r as u16 + b as u16) / 2) as u8;

            pix.color(u32::from_be_bytes([b, r, g, b]));
            pix.mixerm();
            pix.rect(P2(x as i32, 0), 1, height);
        }
    }
}
