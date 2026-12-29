#[path = "../benches/support/mod.rs"]
mod support;

fn main() {
    let mut input = support::input(300, false);
    input.level.time.ticks = 5_000;
    input.options.visual = true;
    println!("{}", serde_json::to_string(&input).unwrap());
}
