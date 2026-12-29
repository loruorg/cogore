//! Each lane accumulates in the same order on scalar and SIMD targets.

#[derive(Clone)]
pub(crate) struct Random(pub u32);

impl Random {
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16777216.0
    }
}

#[inline]
fn reduce(a: [f32; 8]) -> f32 {
    ((a[0] + a[4]) + (a[1] + a[5])) + ((a[2] + a[6]) + (a[3] + a[7]))
}

#[inline]
pub fn dot(x: &[f32], y: &[f32]) -> f32 {
    debug_assert_eq!(x.len(), y.len());
    debug_assert_eq!(x.len() % 8, 0);
    let mut sum = [0.; 8];
    for (a, b) in x.as_chunks::<8>().0.iter().zip(y.as_chunks::<8>().0) {
        for i in 0..8 {
            sum[i] += a[i] * b[i];
        }
    }
    reduce(sum)
}

#[inline]
pub fn add(y: &mut [f32], x: &[f32], k: f32) {
    debug_assert_eq!(x.len(), y.len());
    debug_assert_eq!(x.len() % 8, 0);
    for (a, b) in y
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(x.as_chunks::<8>().0)
    {
        for i in 0..8 {
            a[i] += b[i] * k;
        }
    }
}

pub fn normalize(x: &[f32], y: &mut [f32]) -> f32 {
    let inv = 1. / (dot(x, x) / x.len() as f32 + 1e-5).sqrt();
    for (out, v) in y.iter_mut().zip(x) {
        *out = v * inv;
    }
    inv
}

pub fn norm_back(dy: &[f32], y: &[f32], inv: f32, dx: &mut [f32]) {
    let p = dot(dy, y) / y.len() as f32;
    for ((g, v), u) in dx.iter_mut().zip(y).zip(dy) {
        *g += inv * (u - p * v);
    }
}

pub fn softmax(x: &mut [f32]) -> f32 {
    let m = x.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.;
    for v in x.iter_mut() {
        *v = libm::expf(*v - m);
        sum += *v;
    }
    for v in x {
        *v /= sum;
    }
    m + libm::logf(sum)
}

pub struct Matrix {
    pub weight: Vec<f32>,
    pub grad: Vec<f32>,
    first: Vec<f32>,
    second: Vec<f32>,
}

impl Matrix {
    pub fn new(inputs: usize, outputs: usize, rng: &mut Random) -> Self {
        let size = inputs * outputs;
        let scale = (3. / inputs as f32).sqrt();
        Self {
            weight: (0..size).map(|_| (rng.unit() * 2. - 1.) * scale).collect(),
            grad: vec![0.; size],
            first: vec![0.; size],
            second: vec![0.; size],
        }
    }

    pub fn project(&self, x: &[f32], y: &mut [f32]) {
        y.fill(0.);
        for (row, &v) in self.weight.chunks_exact(y.len()).zip(x) {
            add(y, row, v);
        }
    }

    pub fn back(&mut self, x: &[f32], dy: &[f32], dx: &mut [f32]) {
        for (((a, g), &v), out) in self
            .weight
            .chunks_exact(dy.len())
            .zip(self.grad.chunks_exact_mut(dy.len()))
            .zip(x)
            .zip(dx)
        {
            *out += dot(a, dy);
            add(g, dy, v);
        }
    }

    pub fn update(&mut self, step: &Update) {
        for (((w, m), v), g) in self
            .weight
            .iter_mut()
            .zip(&mut self.first)
            .zip(&mut self.second)
            .zip(&mut self.grad)
        {
            let d = *g * step.clip;
            *m = 0.9 * *m + 0.1 * d;
            *v = 0.99 * *v + 0.01 * d * d;
            *w = *w * step.retain - step.alpha * *m / ((*v * step.correct).sqrt() + 1e-8);
            *g = 0.;
        }
    }
}

pub struct Update {
    pub clip: f32,
    pub retain: f32,
    pub alpha: f32,
    pub correct: f32,
}
