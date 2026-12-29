//! Character decoder with a tied input and output table. No host math or entropy.
mod block;
mod math;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod wasm;

use block::Block;
use math::{Matrix, Random, Update, add, dot, norm_back, normalize, softmax};

pub const ALPHABET: &[u8; 32] = b" abcdefghijklmnopqrstuvwxyz.,'?-";
pub const BUDGET: u64 = 270_000_000_000;
const VOCAB: usize = ALPHABET.len();
const CHECK: usize = 8192;

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub width: usize,
    pub layers: usize,
    pub heads: usize,
    pub context: usize,
    pub batch: usize,
    pub rate: f32,
    pub warmup: usize,
    pub decay: f32,
    pub seed: u32,
}

impl Config {
    pub fn valid(&self) -> bool {
        matches!(self.width, 32 | 64 | 96 | 128)
            && (1..=4).contains(&self.layers)
            && matches!(self.heads, 1 | 2 | 4)
            && matches!(self.context, 16 | 32 | 64)
            && matches!(self.batch, 4 | 8 | 16)
            && (0.0001..=1.).contains(&self.rate)
            && self.warmup <= 50
            && (0.0..=1.).contains(&self.decay)
            && self.seed != 0
    }

    pub fn parameters(&self) -> usize {
        self.width * (VOCAB + 10 * self.layers * self.width)
    }

    pub fn steps(&self) -> usize {
        // A forward multiply and add, and two more pairs in reverse. Attention
        // visits the lower triangle once for scores and once for values.
        let products = self.parameters() + self.layers * self.width * (self.context + 1);
        (BUDGET / (6 * products * self.batch * self.context) as u64) as usize
    }
}

fn token(byte: u8) -> Option<u8> {
    ALPHABET.iter().position(|b| *b == byte).map(|i| i as u8)
}

pub struct Trainer {
    pub config: Config,
    pub step: usize,
    pub rate: f32,
    pub norm: f32,
    train: Vec<u8>,
    held: Vec<u8>,
    data: Random,
    table: Matrix,
    blocks: Vec<Block>,
    x: Vec<f32>,
    y: Vec<f32>,
    grad: Vec<f32>,
    beta1: f32,
    beta2: f32,
}

impl Trainer {
    pub fn new(c: Config, corpus: &[u8]) -> Option<Self> {
        if !c.valid() {
            return None;
        }
        let mut parts = corpus.split(|&b| b == b'\n');
        let encode = |s: &[u8]| s.iter().copied().map(token).collect::<Option<Vec<_>>>();
        let train = encode(parts.next()?)?;
        let held = encode(parts.next()?)?;
        if train.len() <= c.context || held.len() <= CHECK || parts.next().is_some() {
            return None;
        }
        let mut rng = Random(c.seed);
        let d = c.width;
        let mut table = Matrix::new(d, VOCAB, &mut rng);
        // The table is stored token-major for the embedding lookup and tied classifier.
        for w in &mut table.weight {
            *w *= 0.45;
        }
        Some(Self {
            config: c,
            step: 0,
            rate: 0.,
            norm: 0.,
            train,
            held,
            data: Random(c.seed.rotate_left(11)),
            table,
            blocks: (0..c.layers).map(|_| Block::new(&c, &mut rng)).collect(),
            x: vec![0.; d],
            y: vec![0.; d],
            grad: vec![0.; c.context * d],
            beta1: 1.,
            beta2: 1.,
        })
    }

    fn forward(&mut self, t: usize, id: u8, logits: &mut [f32; VOCAB]) -> f32 {
        let d = self.config.width;
        let index = id as usize * d;
        self.x.copy_from_slice(&self.table.weight[index..index + d]);
        for block in &mut self.blocks {
            block.forward(t, &mut self.x);
        }
        let inv = normalize(&self.x, &mut self.y);
        for (p, w) in logits.iter_mut().zip(self.table.weight.chunks_exact(d)) {
            *p = dot(&self.y, w);
        }
        inv
    }

    fn sequence(&mut self, start: usize, train: bool) -> f32 {
        let c = self.config;
        let d = c.width;
        let mut loss = 0.;
        let mut logits = [0.; VOCAB];
        let mut dy = [0.; 128];
        let dy = &mut dy[..d];
        self.grad.fill(0.);
        for t in 0..c.context {
            let data = if train { &self.train } else { &self.held };
            let input = data[start + t];
            let label = data[start + t + 1] as usize;
            let inv = self.forward(t, input, &mut logits);
            let target = logits[label];
            loss += softmax(&mut logits) - target;
            if train {
                logits[label] -= 1.;
                dy.fill(0.);
                for ((w, g), p) in self
                    .table
                    .weight
                    .chunks_exact(d)
                    .zip(self.table.grad.chunks_exact_mut(d))
                    .zip(logits)
                {
                    let delta = p / (c.batch * c.context) as f32;
                    add(dy, w, delta);
                    add(g, &self.y, delta);
                }
                norm_back(dy, &self.y, inv, &mut self.grad[t * d..t * d + d]);
            }
        }
        if train {
            for block in self.blocks.iter_mut().rev() {
                block.backward(&mut self.grad, d);
            }
            for (dx, &id) in self.grad.chunks_exact(d).zip(&self.train[start..]) {
                let i = id as usize * d;
                add(&mut self.table.grad[i..i + d], dx, 1.);
            }
        }
        loss / c.context as f32
    }

    fn groups(&mut self) -> impl Iterator<Item = &mut Matrix> {
        std::iter::once(&mut self.table).chain(self.blocks.iter_mut().flat_map(|b| &mut b.weights))
    }

    pub fn advance(&mut self) -> f32 {
        let c = self.config;
        assert!(self.step < c.steps());
        let mut loss = 0.;
        for _ in 0..c.batch {
            let start = self.data.next() as usize % (self.train.len() - c.context);
            loss += self.sequence(start, true);
        }
        self.step += 1;
        self.norm = self
            .groups()
            .map(|w| dot(&w.grad, &w.grad))
            .sum::<f32>()
            .sqrt();
        let warm = c.steps() * c.warmup / 100;
        self.rate = c.rate
            * if self.step <= warm {
                self.step as f32 / warm as f32
            } else {
                let phase = (self.step - warm) as f32 / (c.steps() - warm) as f32;
                0.55 + 0.45 * libm::cosf(std::f32::consts::PI * phase)
            };
        self.beta1 *= 0.9;
        self.beta2 *= 0.99;
        let update = Update {
            clip: 1. / self.norm.max(1.),
            retain: 1. - self.rate * c.decay,
            alpha: self.rate / (1. - self.beta1),
            correct: 1. / (1. - self.beta2),
        };
        for w in self.groups() {
            w.update(&update);
        }
        loss / c.batch as f32
    }

    pub fn validate(&mut self) -> f32 {
        let n = CHECK / self.config.context;
        let mut sum = 0_f64;
        for i in 0..n {
            sum += self.sequence(i * self.config.context, false) as f64;
        }
        (sum / n as f64) as f32
    }

    /// Sampling has an independent random stream. Even the number of previews can vary.
    pub fn sample(&mut self, prompt: &[u8], temp: f32, seed: u32, count: usize) -> Vec<u8> {
        let mut rng = Random(seed.max(1));
        let mut ids: Vec<_> = prompt
            .iter()
            .map(|c| token(c.to_ascii_lowercase()).unwrap_or(0))
            .collect();
        if ids.is_empty() {
            ids.push(0);
        }
        let mut logits = [0.; VOCAB];
        let mut text = Vec::with_capacity(count);
        // Retain the preceding half window at a boundary, so long previews
        // can reuse the key and value cache between boundaries.
        let mut start = ids.len().saturating_sub(self.config.context);
        let mut next = start;
        for _ in 0..count {
            if ids.len() - start > self.config.context {
                start += self.config.context / 2;
                next = start;
            }
            for (i, &id) in ids[next..].iter().enumerate() {
                self.forward(next + i - start, id, &mut logits);
            }
            next = ids.len();
            for l in &mut logits {
                *l /= temp;
            }
            softmax(&mut logits);
            let mut r = rng.unit();
            let id = logits
                .iter()
                .position(|p| {
                    r -= p;
                    r <= 0.
                })
                .unwrap_or(VOCAB - 1);
            ids.push(id as u8);
            text.push(ALPHABET[id]);
        }
        text
    }
}
