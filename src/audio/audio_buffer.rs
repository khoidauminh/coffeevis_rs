use std::collections::VecDeque;
use winit::window::Window;

use crate::math::Cplx;
use crate::math::interpolate::decay;

const SILENCE_LIMIT: f32 = 0.0001;
const AMP_PERSIST_LIMIT: f32 = 0.01;
const REACT_FACTOR: f32 = 0.98;

const BUFFER_CAPACITY: usize = 1 << 18;

pub struct AudioBuffer {
    data: VecDeque<Cplx>,
    latest: Vec<Cplx>,
    
    last_arrived_samples_count: usize,
    unread_samples_count: usize,
    
    sample_rate: usize,

    silent: u8,

    max: f32,

    normalize: bool,

    reads_since_last_write: usize,
    recommended_proportion: f32,

    window: Option<&'static dyn Window>,
}

impl AudioBuffer {
    pub const fn new() -> Self {
        Self {
            data: VecDeque::new(),
            latest: Vec::new(),

            last_arrived_samples_count: 0,
            unread_samples_count: 0,

            sample_rate: 44100,

            silent: 0,

            max: 0.0,

            normalize: true,

            reads_since_last_write: 0,
            recommended_proportion: 0.5,

            window: None,
        }
    }

    pub fn post_init(&mut self) {
        self.data.reserve_exact(BUFFER_CAPACITY);
    }

    pub fn init_realtime_wakeup(&mut self, w: &'static dyn Window) {
        if self.window.is_some() {
            panic!("Already initialized!");
        }

        self.window = Some(w);
    }

    pub fn set_sample_rate(&mut self, rate: usize) {
        self.sample_rate = rate;
    }

    pub fn deinit_realtime_wakeup(&mut self) {
        self.window = None;
    }

    pub fn silent(&self) -> u8 {
        self.silent
    }

    pub fn update_read_stat(&mut self) {
        self.reads_since_last_write += 1;
    }

    pub fn get_recommended_proportion(&self) -> f32 {
        self.recommended_proportion
    }
    
    pub fn update_write_stat(&mut self) {
        self.recommended_proportion = 1.0 / (self.reads_since_last_write + 1) as f32;
        self.reads_since_last_write = 0;
    }

    pub fn read_from_input(&mut self, in_buffer: &[f32]) {
        let copysize = in_buffer.len() / 2;

        self.latest.clear();
        self.latest.extend(in_buffer.chunks_exact(2).map(Cplx::from_slice));
        self.post_process();

        self.data.extend(&self.latest);
        self.data.retain_back(BUFFER_CAPACITY);

        self.update_write_stat();

        self.last_arrived_samples_count = copysize;
        self.unread_samples_count += copysize;
    }

    pub fn set_normalize(&mut self, b: bool) {
        self.normalize = b;
    }

    fn post_process(&mut self) {
        let max = {
            let mut max = 0.0f32;

            for i in self.latest.iter() {
                max = max.max(i.max());
            }

            max
        };

        self.max = decay(self.max, max, REACT_FACTOR);

        if self.max < SILENCE_LIMIT {
            self.silent = self.silent.saturating_add(1);
            return;
        }

        self.silent = 0;

        if let Some(w) = self.window.as_ref() {
            w.request_redraw();
        }

        if self.normalize {
            let scale: f32 = 1.0 / self.max.max(AMP_PERSIST_LIMIT);

            for i in self.latest.iter_mut() {
                *i *= scale;
            }
        }
    }

    #[allow(unused)]
    /// Read all the data and consume them.
    pub fn get_new<C: Extend<Cplx>>(&mut self, container: &mut C) {
        container.extend(self.data.iter().cloned());
        self.data.clear();
        self.update_read_stat();
    }

    #[allow(unused)]
    // Get a portion of all the new samples at a time, consume said proportion.
    pub fn get_partial<C: Extend<Cplx>>(&mut self, container: &mut C, amount: f32) {
        let amount = (self.data.len() as f32 * amount.clamp(0.0, 1.0)) as usize;
        container.extend(self.data.iter().take(amount).cloned());
        self.data.retain_back(self.data.len() - amount);
        self.update_read_stat();
    }

    #[allow(unused)]
    /// Peek into the newest samples but dont consume them.
    pub fn peek_latest(&self) -> &[Cplx] {
        &self.latest
    }

    pub fn last_arrived_samples_count(&self) -> usize {
        self.last_arrived_samples_count
    }
}
