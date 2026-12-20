//! Differential fuzz target: feed arbitrary bytes to both the safe Rust port
//! and the pinned C reference (the same hex-framed subprocess oracles used by
//! `tests/`) and assert that the compile result, constant flag, and evaluated
//! bit pattern agree for all four compile modes.

#![no_main]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use tinyexpr_rs::{CompileOptions, compile_bytes_with_options};

const MODES: [CompileOptions; 4] = [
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

fn binary(options: CompileOptions) -> &'static str {
    match (options.pow_from_right, options.natural_log) {
        (false, false) => "c-oracle-default",
        (true, false) => "c-oracle-right",
        (false, true) => "c-oracle-natlog",
        (true, true) => "c-oracle-right-natlog",
    }
}

struct Oracle {
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    _child: Child,
}

impl Oracle {
    fn start(options: CompileOptions, root: &Path) -> Self {
        let binary = root.join("target").join(binary(options));
        let mut child = Command::new(binary)
            .arg("interp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start C oracle");
        let stdin = child.stdin.take().expect("oracle stdin");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout"));
        Oracle {
            stdin,
            stdout,
            _child: child,
        }
    }

    fn query(&mut self, hex_line: &str) -> String {
        writeln!(self.stdin, "{hex_line}").expect("write to C oracle");
        self.stdin.flush().expect("flush C oracle");
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read from C oracle");
        assert_ne!(read, 0, "C oracle exited unexpectedly for {hex_line}");
        line.trim_end_matches(['\n', '\r']).to_owned()
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_owned();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}

fn result(value: f64) -> String {
    if value.is_nan() {
        "N".into()
    } else {
        format!("{:016x}", value.to_bits())
    }
}

fn run_rust(options: CompileOptions, input: &[u8]) -> String {
    match compile_bytes_with_options(input, &[], options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            format!(
                "O 0 {} {} {}",
                i32::from(constant),
                result(first),
                result(first)
            )
        }
        Err(error) => format!("O {} 0 N N", error.position),
    }
}

struct Hub {
    oracles: Vec<Oracle>,
}

fn hub() -> &'static Mutex<Hub> {
    static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
    HUB.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("fuzz crate has a parent");
        let status = Command::new("make")
            .args(["-C"])
            .arg(root)
            .args(["-j", "2", "all"])
            .status()
            .expect("run make for the C oracles");
        assert!(status.success(), "failed to build the C oracles");
        let oracles = MODES.iter().map(|options| Oracle::start(*options, root)).collect();
        Mutex::new(Hub { oracles })
    })
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let input = data;
    let mut hub = hub().lock().expect("oracle hub lock");
    for (options, oracle) in MODES.iter().zip(hub.oracles.iter_mut()) {
        let expected = oracle.query(&hex(input));
        let actual = run_rust(*options, input);
        assert_eq!(
            actual,
            expected,
            "options={options:?} input={}",
            String::from_utf8_lossy(input)
        );
    }
});
