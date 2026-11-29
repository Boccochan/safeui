use rquickjs::{Context, Runtime};
use std::time::Instant;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
const SCRIPT: &str = include_str!("script.js");
fn run(strip: bool) -> String {
    let rt = Runtime::new().unwrap();
    rt.set_memory_limit(64 * 1024 * 1024);
    let steps = Arc::new(AtomicU64::new(0));
    let s2 = steps.clone();
    rt.set_interrupt_handler(Some(Box::new(move || s2.fetch_add(1, Ordering::Relaxed) > 5_000)));
    let ctx = Context::full(&rt).unwrap();
    ctx.with(|ctx| {
        if strip { let _ = ctx.eval::<(), _>("delete globalThis.Date; Math.random = undefined; delete globalThis.eval;"); }
        ctx.eval::<String, _>(SCRIPT).unwrap()
    })
}
fn main() {
    if let Some(p) = std::env::args().nth(1) {
        let src = std::fs::read_to_string(p).unwrap();
        let rt = Runtime::new().unwrap(); let ctx = Context::full(&rt).unwrap();
        let out = ctx.with(|ctx| ctx.eval::<String, _>(src.as_str()).map_err(|e| format!("{e:?}")));
        println!("{}", out.unwrap_or_else(|e| format!("ERROR {e}"))); return;
    }
    let a = run(true); let b = run(true);
    println!("deterministic={} len={}", a == b, a.len());
    println!("typeof checks: {}", &a[a.len().saturating_sub(70)..]);
    let t = Instant::now(); for _ in 0..500 { run(true); } println!("fresh runtime x500: {:?} ({:?}/run)", t.elapsed(), t.elapsed()/500);
    // infinite loop must be interrupted
    let rt = Runtime::new().unwrap(); let n = Arc::new(AtomicU64::new(0)); let n2 = n.clone();
    rt.set_interrupt_handler(Some(Box::new(move || n2.fetch_add(1, Ordering::Relaxed) > 100)));
    let ctx = Context::full(&rt).unwrap();
    let t = Instant::now(); let r = ctx.with(|ctx| ctx.eval::<(), _>("while(true){}"));
    println!("infinite loop interrupted: {} in {:?}", r.is_err(), t.elapsed());
    // memory limit
    let rt = Runtime::new().unwrap(); rt.set_memory_limit(8 * 1024 * 1024);
    let ctx = Context::full(&rt).unwrap();
    let r = ctx.with(|ctx| ctx.eval::<(), _>("const a=[]; for(;;) a.push(new Array(1000).fill(1));"));
    println!("memory bomb stopped: {}", r.is_err());
}
