pub struct ContiguousFixedQueue<T, const N: usize> {
    data: Vec<T>,
}

impl<T, const N: usize> ContiguousFixedQueue<T, N> {
    pub fn new() -> Self where T: Default + Clone {
        Self {
            data: vec![T::default(); N]
        }
    }

    pub fn get_copy(&self) -> [T; N] where T: Clone {
        self.get_slice().as_array().cloned().unwrap()
    }

    fn drain(&mut self) {
        let drain_amount = self.data.len().saturating_sub(N);
        self.data.drain(..drain_amount);
    }

    fn should_drain(&self) -> bool {
        self.data.len() >= const{N * 2}
    }

    pub fn get_slice(&self) -> &[T] {
        &self.data[self.data.len() - N..]
    }

    pub fn len(&self) -> usize {
        N
    }
}

impl<T, const N: usize> Extend<T> for ContiguousFixedQueue<T, N> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.data.extend(iter);

        if self.should_drain() {
            self.drain();
        }
    }
}

pub trait Wrap<T> {
    fn get_wrapped(&self, i: usize) -> &T;
}

impl<T> Wrap<T> for &[T] {
    fn get_wrapped(&self, i: usize) -> &T {
        &self[i % self.len()]
    }
}
