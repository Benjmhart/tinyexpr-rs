#![forbid(unsafe_code)]

use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use tinyexpr_rs::{CompileOptions, Variable, compile_bytes_with_options, compile_with_options};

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

fn run_variables(input: &str) -> String {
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
    let _ = y;
    match compile_with_options(input, &bindings, CompileOptions::default()) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            x.set(4.0);
            test.set(4.0);
            extra.set(10.0);
            output(0, constant, first, compiled.eval())
        }
        Err(error) => output(error.position, false, f64::NAN, f64::NAN),
    }
}

pub fn run_rust(options: CompileOptions, operation: &str, input: &[u8]) -> String {
    if operation == "vars" {
        return run_variables(std::str::from_utf8(input).unwrap());
    }
    match compile_bytes_with_options(input, &[], options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            output(0, constant, first, first)
        }
        Err(error) => output(error.position, false, f64::NAN, f64::NAN),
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
