#![allow(dead_code)]

use std::{
    collections::VecDeque,
    ops::{Add, Mul, Sub},
};

pub struct ContiguousFixedQueue<T> {
    data: Vec<T>,
    length: usize,
}

impl<T> ContiguousFixedQueue<T> {
    pub fn new(length: usize) -> Self
    where
        T: Default + Clone,
    {
        Self {
            data: vec![T::default(); length],
            length,
        }
    }

    pub fn get_copy(&self, out: &mut [T])
    where
        T: Copy,
    {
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

pub struct BoundedQueue<T> {
    data: VecDeque<T>,
    length: usize,
}

impl<T> BoundedQueue<T> {
    pub fn new_empty(length: usize) -> Self
    where
        T: Default + Clone,
    {
        Self {
            data: VecDeque::new(),
            length,
        }
    }

    pub fn new_filled(length: usize) -> Self
    where
        T: Default + Clone,
    {
        Self {
            data: VecDeque::from(vec![T::default(); length]),
            length,
        }
    }

    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, T> {
        self.data.iter()
    }

    pub fn get_copy(&self, out: &mut [T])
    where
        T: Copy,
    {
        for (o, i) in out.iter_mut().zip(self.data.iter()) {
            *o = *i;
        }
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        self.data.get(i)
    }

    pub fn len(&self) -> usize {
        self.length
    }
}

impl<T> Wrap<T> for BoundedQueue<T> {
    fn get_wrapped(&self, i: usize) -> Option<&T> {
        if !self.data.is_empty() {
            self.data.get(i % self.data.len())
        } else {
            None
        }
    }
}

impl<T> Extend<T> for BoundedQueue<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.data.extend(iter);
        self.data.retain_back(self.length);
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
    fn get_wrapped(&self, i: usize) -> Option<&T>;
}

impl<T> Wrap<T> for &[T] {
    fn get_wrapped(&self, i: usize) -> Option<&T> {
        if !self.is_empty() {
            Some(&self[i % self.len()])
        } else {
            None
        }
    }
}

pub struct MovingAverage<T, const N: usize> {
    index: usize,
    data: [T; N],
    sum: T,
    denominator: f32,
}

impl<T, const N: usize> MovingAverage<T, N>
where
    T: Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T> + Copy + Default,
    f32: Mul<T, Output = T>,
{
    pub fn init() -> Self {
        Self {
            index: 0,
            data: [T::default(); N],
            denominator: (N as f32).recip(),
            sum: T::default(),
        }
    }

    pub fn update(&mut self, val: T) -> T {
        self.sum = self.sum - self.data[self.index] + val;

        self.data[self.index] = val;

        self.index += 1;
        if self.index == N {
            self.index = 0;
        }

        self.denominator * self.sum
    }
}

#[derive(Default, Clone, Copy)]
struct NumPair<T> {
    pub index: usize,
    pub value: T,
}

pub struct MovingMaximum<T, const N: usize> {
    data: [NumPair<T>; N],

    head: usize,
    tail: usize,

    len: usize,
    index: usize,
}

impl<T: Default + Copy + PartialOrd, const N: usize> MovingMaximum<T, N> {
    pub fn init() -> Self {
        Self {
            data: [NumPair::default(); N],
            head: 0,
            tail: N - 1,
            len: 0,
            index: 0,
        }
    }

    fn enqueue_tail(&mut self, value: T) {
        self.len += 1;

        self.tail += 1;
        if self.tail == N {
            self.tail = 0;
        }

        self.data[self.tail] = NumPair {
            index: self.index,
            value,
        };

        self.index += 1;
    }

    fn dequeue_head(&mut self) {
        self.len -= 1;

        self.head += 1;
        if self.head == N {
            self.head = 0;
        }
    }

    fn dequeue_tail(&mut self) {
        self.len -= 1;

        if self.tail == 0 {
            self.tail = N;
        }

        self.tail -= 1;
    }

    pub fn update(&mut self, new: T) -> T {
        if self.data[self.head].index + N <= self.index && self.len > 0 {
            self.dequeue_head();
        }

        while self.data[self.tail].value < new && self.len > 0 {
            self.dequeue_tail();
        }

        self.enqueue_tail(new);

        self.data[self.head].value
    }
}
