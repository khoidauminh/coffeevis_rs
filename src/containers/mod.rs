pub struct ContiguousFixedQueue<T> {
    data: Vec<T>,
    length: usize
}

impl<T> ContiguousFixedQueue<T> {
    pub fn new(length: usize) -> Self where T: Default + Clone {
        Self {
            data: vec![T::default(); length],
            length
        }
    }

    pub fn get_copy(&self, out: &mut [T]) where T: Copy {
        out.copy_from_slice(self.get_slice());
    }

    fn drain(&mut self) {
        let drain_amount = self.data.len().saturating_sub(self.length);
        self.data.drain(..drain_amount);
    }

    fn should_drain(&self) -> bool {
        self.data.len() >= self.length * 2
    }

    pub fn get_slice(&self) -> &[T] {
        &self.data[self.data.len() - self.length..]
    }

    pub fn len(&self) -> usize {
        self.length
    }
}

impl<T> Extend<T> for ContiguousFixedQueue<T> {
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
