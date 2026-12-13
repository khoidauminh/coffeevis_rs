use crate::containers::Wrap;
use crate::graphics::P2;
use crate::math::Cplx;
use crate::visualizers::{Visualizer, VisualizerArgs};

pub struct Ring;

impl Visualizer for Ring {
    fn name(&self) -> &'static str {
        "Ring"
    }

    fn perform(&mut self, args: VisualizerArgs) {
        let VisualizerArgs { pix, stream, .. } = args;

        const RANGE: usize = 128;

        let size = pix.logical_height().min(pix.logical_width()) as i32;

        let width = pix.logical_width() as i32;
        let height = pix.logical_height() as i32;

        let width_top_h = width >> 1;
        let height_top_h = height >> 1;

        pix.clear();

        let rate = -1.0 / RANGE as f32;

        let loop_range = size as usize * 2;

        for i in 1..loop_range {
            let di = i * RANGE / loop_range;

            let smp = *stream.peek_latest().get_wrapped(di) - stream.peek_latest().get_wrapped(i.saturating_sub(1)).scale(0.7);

            let p = (smp * Cplx::new(0.65, 0.0) + Cplx::new(0.4, 0.4))
                * crate::math::cos_sin(di as f32 * rate);
            let x = (p.0 * size as f32) as i32;
            let y = (p.1 * size as f32) as i32;

            let int = (smp.l1_norm() * 128.0) as u8;

            pix.color(u32::from_be_bytes([
                255,
                ((128 + x.abs() * 64 / size) as u8).saturating_sub(int),
                255,
                ((128 + y.abs() * 64 / size) as u8).saturating_add(int),
            ]));
            pix.mixerd();
            pix.plot(P2(x / 2 + width_top_h, y / 2 + height_top_h));
        }
    }
}
