//! One instance per worker. The host writes only to the buffer returned by reserve.
use super::{Config, Trainer};
use std::cell::RefCell;
thread_local! {
    static MODEL:RefCell<Option<Trainer>>=const {RefCell::new(None)};
    static BUFFER:RefCell<Vec<u8>>=const {RefCell::new(Vec::new())};
}

fn with<T>(f: impl FnOnce(&mut Trainer) -> T) -> T {
    MODEL.with_borrow_mut(|slot| f(slot.as_mut().expect("Initialize the trainer first")))
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    assert!(len <= 512000);
    BUFFER.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn init(
    width: usize,
    layers: usize,
    heads: usize,
    context: usize,
    batch: usize,
    rate: f32,
    warmup: usize,
    decay: f32,
    seed: u32,
) -> usize {
    let c = Config {
        width,
        layers,
        heads,
        context,
        batch,
        rate,
        warmup,
        decay,
        seed,
    };
    let Some(model) = BUFFER.with_borrow(|b| Trainer::new(c, b)) else {
        return 0;
    };
    MODEL.set(Some(model));
    c.steps()
}

#[unsafe(no_mangle)]
pub extern "C" fn advance() -> f32 {
    with(Trainer::advance)
}
#[unsafe(no_mangle)]
pub extern "C" fn validate() -> f32 {
    with(Trainer::validate)
}
#[unsafe(no_mangle)]
pub extern "C" fn norm() -> f32 {
    with(|m| m.norm)
}
#[unsafe(no_mangle)]
pub extern "C" fn rate() -> f32 {
    with(|m| m.rate)
}
#[unsafe(no_mangle)]
pub extern "C" fn sample(temp: f32, seed: u32, count: usize) -> *const u8 {
    assert!((0.1..=2.).contains(&temp) && count <= 256);
    BUFFER.with_borrow_mut(|b| {
        *b = with(|m| m.sample(b, temp, seed, count));
        b.as_ptr()
    })
}
