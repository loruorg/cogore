//! Pre-normalized decoder block. The reverse pass reuses the forward activations.
use crate::math::{Matrix, Random, add, dot, norm_back, normalize, softmax};

struct Frame {
    norm: Vec<f32>,
    inv: f32,
    qkv: Vec<f32>,
    prob: Vec<f32>,
    mix: Vec<f32>,
    hidden: Vec<f32>,
    inv_hidden: f32,
    gate_up: Vec<f32>,
    product: Vec<f32>,
    dqkv: Vec<f32>,
}

impl Frame {
    fn new(d: usize, heads: usize, t: usize) -> Self {
        Self {
            norm: vec![0.; d],
            inv: 0.,
            qkv: vec![0.; 3 * d],
            prob: vec![0.; heads * (t + 1)],
            mix: vec![0.; d],
            hidden: vec![0.; d],
            inv_hidden: 0.,
            gate_up: vec![0.; 4 * d],
            product: vec![0.; 2 * d],
            dqkv: vec![0.; 3 * d],
        }
    }
}

pub struct Block {
    pub weights: [Matrix; 4],
    frames: Vec<Frame>,
    rope: Vec<Vec<(f32, f32)>>,
    head: usize,
    scale: f32,
    residual: f32,
    scratch: Vec<f32>,
}

fn rotate(x: &mut [f32], rope: &[(f32, f32)], direction: f32) {
    for (pair, &(c, s)) in x.as_chunks_mut::<2>().0.iter_mut().zip(rope.iter().cycle()) {
        let (u, v) = (pair[0], pair[1]);
        pair[0] = c * u - direction * s * v;
        pair[1] = c * v + direction * s * u;
    }
}

impl Block {
    pub fn new(c: &crate::Config, rng: &mut Random) -> Self {
        let d = c.width;
        let head = d / c.heads;
        let rope = (0..c.context)
            .map(|t| {
                (0..head / 2)
                    .map(|i| {
                        let theta = (t as f32) * libm::powf(10000., -2. * i as f32 / head as f32);
                        (libm::cosf(theta), libm::sinf(theta))
                    })
                    .collect()
            })
            .collect();
        Self {
            weights: [
                Matrix::new(d, 3 * d, rng),
                Matrix::new(d, d, rng),
                Matrix::new(d, 4 * d, rng),
                Matrix::new(2 * d, d, rng),
            ],
            frames: (0..c.context).map(|t| Frame::new(d, c.heads, t)).collect(),
            rope,
            head,
            scale: 1. / (head as f32).sqrt(),
            residual: 1. / (2. * c.layers as f32).sqrt(),
            scratch: vec![0.; 6 * d],
        }
    }

    pub fn forward(&mut self, t: usize, x: &mut [f32]) {
        let d = x.len();
        let [qkv, out, gate, down] = &self.weights;
        let f = &mut self.frames[t];
        f.inv = normalize(x, &mut f.norm);
        qkv.project(&f.norm, &mut f.qkv);
        rotate(&mut f.qkv[..2 * d], &self.rope[t], 1.);
        let (mix, query) = self.scratch.split_at_mut(d);
        mix.fill(0.);
        query[..d].copy_from_slice(&f.qkv[..d]);
        // Only keys at or before t appear in the softmax denominator.
        for h in (0..d).step_by(self.head) {
            let (q, p) = query.split_at_mut(d);
            let p = &mut p[..=t];
            let q = &q[h..h + self.head];
            for (j, v) in p.iter_mut().enumerate() {
                *v = dot(q, &self.frames[j].qkv[d + h..d + h + self.head]) * self.scale;
            }
            softmax(p);
            for (j, &v) in p.iter().enumerate() {
                add(
                    &mut mix[h..h + self.head],
                    &self.frames[j].qkv[2 * d + h..2 * d + h + self.head],
                    v,
                );
            }
            let a = h / self.head * (t + 1);
            self.frames[t].prob[a..a + t + 1].copy_from_slice(p);
        }
        let f = &mut self.frames[t];
        f.mix.copy_from_slice(mix);
        out.project(mix, &mut query[..d]);
        add(x, &query[..d], self.residual);
        f.inv_hidden = normalize(x, &mut f.hidden);
        gate.project(&f.hidden, &mut f.gate_up);
        let (a, b) = f.gate_up.split_at(2 * d);
        for i in 0..2 * d {
            f.product[i] = a[i] / (1. + libm::expf(-a[i])) * b[i];
        }
        down.project(&f.product, &mut query[..d]);
        add(x, &query[..d], self.residual);
    }

    pub fn backward(&mut self, grad: &mut [f32], d: usize) {
        let [qkv, out, gate, down] = &mut self.weights;
        let (dy, rest) = self.scratch.split_at_mut(d);
        let (du, dn) = rest.split_at_mut(4 * d);
        for (t, dx) in grad.chunks_exact_mut(d).enumerate() {
            let f = &mut self.frames[t];
            f.dqkv.fill(0.);
            dy.fill(0.);
            add(dy, dx, self.residual);
            du.fill(0.);
            down.back(&f.product, dy, &mut du[..2 * d]);
            for i in 0..2 * d {
                let a = f.gate_up[i];
                let sig = 1. / (1. + libm::expf(-a));
                du[2 * d + i] = du[i] * a * sig;
                du[i] *= f.gate_up[2 * d + i] * sig * (1. + a * (1. - sig));
            }
            dn.fill(0.);
            gate.back(&f.hidden, du, dn);
            norm_back(dn, &f.hidden, f.inv_hidden, dx);
            dy.fill(0.);
            add(dy, dx, self.residual);
            dn.fill(0.);
            out.back(&f.mix, dy, dn);
            // Keep the adjoint of the attention output until all value gradients are clear.
            f.mix.copy_from_slice(dn);
        }
        // Reverse time ensures all later queries have contributed to this key and value.
        for (t, dx) in grad.chunks_exact_mut(d).enumerate().rev() {
            dy.copy_from_slice(&self.frames[t].qkv[..d]);
            dn.copy_from_slice(&self.frames[t].mix);
            for h in (0..d).step_by(self.head) {
                let start = h / self.head * (t + 1);
                let g = &dn[h..h + self.head];
                let mut avg = 0.;
                for (j, u) in du[..=t].iter_mut().enumerate() {
                    *u = dot(g, &self.frames[j].qkv[2 * d + h..2 * d + h + self.head]);
                    avg += *u * self.frames[t].prob[start + j];
                }
                let (scores, dq) = du.split_at_mut(t + 1);
                let dq = &mut dq[..self.head];
                dq.fill(0.);
                for (j, &u) in scores.iter().enumerate() {
                    let p = self.frames[t].prob[start + j];
                    let ds = p * (u - avg) * self.scale;
                    let kv = &mut self.frames[j];
                    add(&mut kv.dqkv[2 * d + h..2 * d + h + self.head], g, p);
                    add(
                        &mut kv.dqkv[d + h..d + h + self.head],
                        &dy[h..h + self.head],
                        ds,
                    );
                    let key = &kv.qkv[d + h..d + h + self.head];
                    add(dq, key, ds);
                }
                self.frames[t].dqkv[h..h + self.head].copy_from_slice(dq);
            }
            let f = &mut self.frames[t];
            rotate(&mut f.dqkv[..2 * d], &self.rope[t], -1.);
            dn.fill(0.);
            qkv.back(&f.norm, &f.dqkv, dn);
            norm_back(dn, &f.norm, f.inv, dx);
        }
    }
}
