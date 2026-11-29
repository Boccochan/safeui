use boa_engine::{Context, Source};
use std::time::Instant;
const SCRIPT: &str = include_str!("script.js");
fn run(strip: bool) -> String {
    let mut ctx = Context::default();
    if strip { ctx.eval(Source::from_bytes("delete globalThis.Date; Math.random = undefined; delete globalThis.eval;")).unwrap(); }
    let v = ctx.eval(Source::from_bytes(SCRIPT)).unwrap();
    v.to_string(&mut ctx).unwrap().to_std_string_escaped()
}
fn main() {
    if let Some(p) = std::env::args().nth(1) {
        let src = std::fs::read_to_string(p).unwrap();
        let mut ctx = Context::default();
        match ctx.eval(Source::from_bytes(&src)) { Ok(v) => println!("{}", v.to_string(&mut ctx).unwrap().to_std_string_escaped()), Err(e) => println!("ERROR {e}") }
        return;
    }
    let a = run(true); let b = run(true);
    println!("deterministic={} len={}", a == b, a.len());
    println!("typeof checks: {}", &a[a.len().saturating_sub(70)..]);
    let t = Instant::now(); for _ in 0..500 { run(true); } println!("fresh context x500: {:?} ({:?}/run)", t.elapsed(), t.elapsed()/500);
    let mut ctx = Context::default();
    ctx.runtime_limits_mut().set_loop_iteration_limit(100_000);
    let t = Instant::now(); let r = ctx.eval(Source::from_bytes("while(true){}"));
    println!("infinite loop interrupted: {} in {:?}", r.is_err(), t.elapsed());
}
