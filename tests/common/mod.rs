#![forbid(unsafe_code)]

use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use tinyexpr_rs::{
    CompileOptions, Error, ErrorKind, Variable, compile_bytes_with_options, interp,
};

pub const MODES: [CompileOptions; 4] = [
    CompileOptions {
        pow_from_right: false,
        natural_log: false,
    },
    CompileOptions {
        pow_from_right: true,
        natural_log: false,
    },
    CompileOptions {
        pow_from_right: false,
        natural_log: true,
    },
    CompileOptions {
        pow_from_right: true,
        natural_log: true,
    },
];

pub fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}
fn binary(options: CompileOptions) -> &'static str {
    match (options.pow_from_right, options.natural_log) {
        (false, false) => "c-oracle-default",
        (true, false) => "c-oracle-right",
        (false, true) => "c-oracle-natlog",
        (true, true) => "c-oracle-right-natlog",
    }
}
fn root() -> &'static PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert!(
            Command::new("make")
                .args(["-j", "2", "all"])
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        root
    })
}
pub fn run_c(options: CompileOptions, operation: &str, inputs: &[Vec<u8>]) -> Vec<String> {
    let mut payload = Vec::new();
    for input in inputs {
        payload.extend_from_slice(hex(input).as_bytes());
        payload.push(b'\n');
    }
    let mut child = Command::new(root().join("target").join(binary(options)))
        .arg(operation)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(&payload));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(output.status.success(), "oracle failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), inputs.len());
    lines
}
fn result(value: f64) -> String {
    if value.is_nan() {
        "N".into()
    } else {
        format!("{:016x}", value.to_bits())
    }
}
fn output(error: i32, constant: bool, first: f64, second: f64) -> String {
    format!(
        "O {error} {} {} {}",
        i32::from(constant),
        result(first),
        result(second)
    )
}

pub fn assert_error_kind(error: &Error) {
    if error.position == -1 {
        assert_eq!(
            error.kind,
            ErrorKind::DepthLimit,
            "expected DepthLimit for position -1, got {error:?}"
        );
    } else {
        assert!(
            error.position >= 1,
            "expected position >= 1 for syntax error, got {error:?}"
        );
        assert_eq!(
            error.kind,
            ErrorKind::Syntax,
            "expected Syntax for position {}, got {error:?}",
            error.position
        );
    }
}

fn sum0(_: &[f64]) -> f64 {
    6.0
}
fn sum1(args: &[f64]) -> f64 {
    args[0] * 2.0
}
fn sum(args: &[f64]) -> f64 {
    args.iter().sum()
}
fn pure1(args: &[f64]) -> f64 {
    args[0] + 0.5
}

fn left_sum(args: &[f64]) -> f64 {
    let mut acc = args[0];
    for &arg in &args[1..] {
        acc += arg;
    }
    acc
}
fn ext_f0(_: &[f64]) -> f64 {
    1.5
}
fn ext_f1(args: &[f64]) -> f64 {
    args[0] * 2.5 + 0.25
}
fn ext_f2(args: &[f64]) -> f64 {
    (args[0] + args[1]) * 1.5
}
fn sh_sin(args: &[f64]) -> f64 {
    args[0] + 100.0
}
fn sh_log(args: &[f64]) -> f64 {
    args[0] * 3.0
}
fn sh_pow(args: &[f64]) -> f64 {
    args[0] - args[1]
}

fn run_variables(options: CompileOptions, input: &[u8]) -> String {
    let x = Cell::new(2.0);
    let y = Cell::new(3.0);
    let f = Cell::new(5.0);
    let test = Cell::new(0.0);
    let extra = Cell::new(0.0);
    let c0 = |_: &[f64]| extra.get() + 6.0;
    let c1 = |args: &[f64]| extra.get() + args[0] * 2.0;
    let c2 = |args: &[f64]| extra.get() + args[0] + args[1];
    let cells = [5.0, 6.0, 7.0, 8.0, 9.0];
    let cell = |args: &[f64]| cells[args[0] as usize];
    let bindings = [
        Variable::new("x", &x),
        Variable::new("y", &y),
        Variable::new("f", &f),
        Variable::new("te_st", &test),
        Variable::function("sum0", 0, false, &sum0),
        Variable::function("sum1", 1, false, &sum1),
        Variable::function("sum2", 2, false, &sum),
        Variable::function("sum3", 3, false, &sum),
        Variable::function("sum4", 4, false, &sum),
        Variable::function("sum5", 5, false, &sum),
        Variable::function("sum6", 6, false, &sum),
        Variable::function("sum7", 7, false, &sum),
        Variable::function("pure1", 1, true, &pure1),
        Variable::function("impure1", 1, false, &pure1),
        Variable::function("c0", 0, false, &c0),
        Variable::function("c1", 1, false, &c1),
        Variable::function("c2", 2, false, &c2),
        Variable::function("cell", 1, false, &cell),
    ];
    match compile_bytes_with_options(input, &bindings, options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            x.set(4.0);
            test.set(4.0);
            extra.set(10.0);
            output(0, constant, first, compiled.eval())
        }
        Err(error) => {
            assert_error_kind(&error);
            output(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

fn run_vars_ext(options: CompileOptions, input: &[u8]) -> String {
    let x = Cell::new(2.0);
    let y = Cell::new(-3.5);
    let z = Cell::new(0.0);
    let negz = Cell::new(-0.0);
    let frac = Cell::new(0.25);
    let big = Cell::new(4294967295.0);
    let nanv = Cell::new(f64::NAN);
    let infv = Cell::new(f64::INFINITY);
    let ninfv = Cell::new(f64::NEG_INFINITY);
    let extra = Cell::new(0.5);
    let const_ctx = 3.25f64;

    let cl0 = |_: &[f64]| extra.get() + 1.5;
    let cl1 = |args: &[f64]| extra.get() + args[0] * 2.0;
    let cln = |args: &[f64]| {
        let mut acc = extra.get();
        for &arg in args {
            acc += arg;
        }
        acc
    };
    let pcl0 = |_: &[f64]| const_ctx + 1.5;
    let pcl1 = |args: &[f64]| const_ctx + args[0] * 2.0;
    let pcln = |args: &[f64]| {
        let mut acc = const_ctx;
        for &arg in args {
            acc += arg;
        }
        acc
    };

    let bindings = [
        Variable::new("x", &x),
        Variable::new("y", &y),
        Variable::new("z", &z),
        Variable::new("negz", &negz),
        Variable::new("frac", &frac),
        Variable::new("big", &big),
        Variable::new("nanv", &nanv),
        Variable::new("infv", &infv),
        Variable::new("ninfv", &ninfv),
        Variable::function("f0", 0, false, &ext_f0),
        Variable::function("f1", 1, false, &ext_f1),
        Variable::function("f2", 2, false, &ext_f2),
        Variable::function("f3", 3, false, &left_sum),
        Variable::function("f4", 4, false, &left_sum),
        Variable::function("f5", 5, false, &left_sum),
        Variable::function("f6", 6, false, &left_sum),
        Variable::function("f7", 7, false, &left_sum),
        Variable::function("pf0", 0, true, &ext_f0),
        Variable::function("pf1", 1, true, &ext_f1),
        Variable::function("pf2", 2, true, &ext_f2),
        Variable::function("pf3", 3, true, &left_sum),
        Variable::function("pf4", 4, true, &left_sum),
        Variable::function("pf5", 5, true, &left_sum),
        Variable::function("pf6", 6, true, &left_sum),
        Variable::function("pf7", 7, true, &left_sum),
        Variable::function("cl0", 0, false, &cl0),
        Variable::function("cl1", 1, false, &cl1),
        Variable::function("cl2", 2, false, &cln),
        Variable::function("cl3", 3, false, &cln),
        Variable::function("cl4", 4, false, &cln),
        Variable::function("cl5", 5, false, &cln),
        Variable::function("cl6", 6, false, &cln),
        Variable::function("cl7", 7, false, &cln),
        Variable::function("pcl0", 0, true, &pcl0),
        Variable::function("pcl1", 1, true, &pcl1),
        Variable::function("pcl2", 2, true, &pcln),
        Variable::function("pcl3", 3, true, &pcln),
        Variable::function("pcl4", 4, true, &pcln),
        Variable::function("pcl5", 5, true, &pcln),
        Variable::function("pcl6", 6, true, &pcln),
        Variable::function("pcl7", 7, true, &pcln),
    ];
    match compile_bytes_with_options(input, &bindings, options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            x.set(-4.25);
            y.set(0.0);
            z.set(-0.0);
            negz.set(5.0);
            frac.set(-1.75);
            big.set(20.0);
            nanv.set(1.5);
            infv.set(f64::NEG_INFINITY);
            ninfv.set(f64::NAN);
            extra.set(-7.25);
            output(0, constant, first, compiled.eval())
        }
        Err(error) => {
            assert_error_kind(&error);
            output(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

fn run_shadow(options: CompileOptions, input: &[u8]) -> String {
    let pi = Cell::new(10.0);
    let e = Cell::new(-2.0);
    let bindings = [
        Variable::new("pi", &pi),
        Variable::new("e", &e),
        Variable::function("sin", 1, false, &sh_sin),
        Variable::function("log", 1, true, &sh_log),
        Variable::function("pow", 2, true, &sh_pow),
    ];
    match compile_bytes_with_options(input, &bindings, options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            pi.set(20.0);
            e.set(3.0);
            output(0, constant, first, compiled.eval())
        }
        Err(error) => {
            assert_error_kind(&error);
            output(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

pub fn run_rust(options: CompileOptions, operation: &str, input: &[u8]) -> String {
    match operation {
        "vars" => run_variables(options, input),
        "vars_ext" => run_vars_ext(options, input),
        "shadow" => run_shadow(options, input),
        "te_interp" => {
            let text = std::str::from_utf8(input).expect("te_interp expects valid UTF-8");
            match interp(text) {
                Ok(value) => output(0, false, value, value),
                Err(error) => {
                    assert_error_kind(&error);
                    output(error.position, false, f64::NAN, f64::NAN)
                }
            }
        }
        _ => match compile_bytes_with_options(input, &[], options) {
            Ok(compiled) => {
                let constant = compiled.is_constant();
                let first = compiled.eval();
                output(0, constant, first, first)
            }
            Err(error) => {
                assert_error_kind(&error);
                output(error.position, false, f64::NAN, f64::NAN)
            }
        },
    }
}

pub fn compare(options: CompileOptions, operation: &str, inputs: &[Vec<u8>]) {
    let expected = run_c(options, operation, inputs);
    let mut failures = Vec::new();
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = run_rust(options, operation, input);
        if actual != expected {
            failures.push(format!(
                "input={}\nC={expected}\nRust={actual}",
                String::from_utf8_lossy(input)
            ));
            if failures.len() == 5 {
                break;
            }
        }
    }
    assert!(
        failures.is_empty(),
        "options={options:?}\n{}",
        failures.join("\n---\n")
    );
}
