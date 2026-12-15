#![forbid(unsafe_code)]
use std::cell::Cell;
use std::hint::black_box;
use std::time::Instant;
use tinyexpr_rs::{Variable, compile};

#[derive(Clone, Copy)]
struct Bench<'a> {
    name: &'a str,
    expression: &'a str,
    bindings: &'a [Variable<'a>],
    x: &'a Cell<f64>,
    y: &'a Cell<f64>,
    iterations: usize,
    samples: usize,
}

fn run(bench: Bench<'_>, mode: u8) {
    for _ in 0..bench.samples {
        let start = Instant::now();
        let mut checksum = 0u64;
        if mode == 2 {
            let compiled = compile(bench.expression, bench.bindings).unwrap();
            for index in 0..bench.iterations {
                bench.x.set(1.0 + (index % 10) as f64);
                bench.y.set(1.0 + (index % 5) as f64);
                checksum = checksum.wrapping_add(compiled.eval().to_bits());
            }
            black_box(&compiled);
        } else {
            for _ in 0..bench.iterations {
                let compiled = compile(bench.expression, bench.bindings).unwrap();
                checksum += u64::from(compiled.is_constant());
                if mode == 1 {
                    checksum = checksum.wrapping_add(compiled.eval().to_bits());
                }
                black_box(&compiled);
            }
        }
        println!(
            "rust,{},{:.9},{},{}",
            bench.name,
            start.elapsed().as_secs_f64(),
            bench.iterations,
            checksum
        );
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        std::process::exit(2);
    }
    let expression = std::fs::read_to_string(&args[1]).unwrap();
    let expression = expression.trim_end();
    let iterations: usize = args[2].parse().unwrap();
    let samples: usize = args[3].parse().unwrap();
    let x = Cell::new(2.0);
    let y = Cell::new(3.0);
    let bindings = [Variable::new("x", &x), Variable::new("y", &y)];
    let base = Bench {
        name: "",
        expression,
        bindings: &bindings,
        x: &x,
        y: &y,
        iterations,
        samples,
    };
    run(
        Bench {
            name: "compile",
            ..base
        },
        0,
    );
    run(
        Bench {
            name: "compile_eval",
            ..base
        },
        1,
    );
    run(
        Bench {
            name: "repeated_eval",
            ..base
        },
        2,
    );
}
