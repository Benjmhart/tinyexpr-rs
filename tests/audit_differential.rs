#![forbid(unsafe_code)]

use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tinyexpr_rs::{
    CompileOptions, Error, ErrorKind, Variable, compile, compile_bytes, compile_bytes_with_options,
    compile_with_options, interp,
};

const SEED: u64 = 0x51a7_c0de_6767_1111;
const MIN_TOTAL_CASES: usize = 50_000;
const MAX_SINGLE_INPUT_TIME: Duration = Duration::from_secs(1);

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

const UNARY_BUILTINS: [&str; 17] = [
    "abs", "acos", "asin", "atan", "ceil", "cos", "cosh", "exp", "floor", "ln", "log", "log10",
    "sin", "sinh", "sqrt", "tan", "tanh",
];

const BINARY_OPS: [&str; 15] = [
    "+", "-", "*", "/", "%", "^", "==", "!=", "<", "<=", ">", ">=", "&&", "||", ",",
];

const VAR_EXT_NAMES: [&str; 9] = [
    "x", "y", "z", "negz", "frac", "big", "nanv", "infv", "ninfv",
];

const VAR_EXT_CALLS: [(u8, &str); 32] = [
    (0, "f0"),
    (1, "f1"),
    (2, "f2"),
    (3, "f3"),
    (4, "f4"),
    (5, "f5"),
    (6, "f6"),
    (7, "f7"),
    (0, "pf0"),
    (1, "pf1"),
    (2, "pf2"),
    (3, "pf3"),
    (4, "pf4"),
    (5, "pf5"),
    (6, "pf6"),
    (7, "pf7"),
    (0, "cl0"),
    (1, "cl1"),
    (2, "cl2"),
    (3, "cl3"),
    (4, "cl4"),
    (5, "cl5"),
    (6, "cl6"),
    (7, "cl7"),
    (0, "pcl0"),
    (1, "pcl1"),
    (2, "pcl2"),
    (3, "pcl3"),
    (4, "pcl4"),
    (5, "pcl5"),
    (6, "pcl6"),
    (7, "pcl7"),
];

#[derive(Default)]
struct Stats {
    structured: usize,
    mutated_bytes: usize,
    numeric_and_tokens: usize,
    vars_ext: usize,
    shadow: usize,
    deep_nesting: usize,
    te_interp_direct: usize,
    skipped_non_utf8: usize,
    skipped_oracle: usize,
    skipped_other: usize,
    max_input_time: Duration,
}

impl Stats {
    fn total(&self) -> usize {
        self.structured
            + self.mutated_bytes
            + self.numeric_and_tokens
            + self.vars_ext
            + self.shadow
            + self.deep_nesting
            + self.te_interp_direct
    }

    fn total_skipped(&self) -> usize {
        self.skipped_non_utf8 + self.skipped_oracle + self.skipped_other
    }
}

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        // SplitMix64 for fast, high-quality deterministic pseudo-random bytes.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next_u64() % limit as u64) as usize
    }

    fn byte(&mut self) -> u8 {
        (self.next_u64() & 0xff) as u8
    }

    fn bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

fn hex(bytes: &[u8]) -> String {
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

fn oracle_root() -> &'static PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let status = Command::new("make")
            .args(["-j", "2", "all"])
            .current_dir(&root)
            .status()
            .expect("failed to invoke make to build C oracles");
        assert!(status.success(), "failed to build C oracles: {status}");
        root
    })
}

fn run_c(options: CompileOptions, operation: &str, inputs: &[Vec<u8>]) -> Vec<String> {
    let mut payload = Vec::with_capacity(inputs.len() * 32);
    for input in inputs {
        payload.extend_from_slice(hex(input).as_bytes());
        payload.push(b'\n');
    }
    let mut child = Command::new(oracle_root().join("target").join(binary(options)))
        .arg(operation)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn C oracle");
    let mut stdin = child.stdin.take().expect("oracle stdin missing");
    let writer = std::thread::spawn(move || stdin.write_all(&payload));
    let output = child
        .wait_with_output()
        .expect("failed waiting on C oracle");
    writer
        .join()
        .expect("stdin writer panicked")
        .expect("stdin write failed");
    assert!(
        output.status.success(),
        "seed={SEED:#x} C oracle failed ({options:?}, {operation}): {output:?}"
    );
    let stdout = String::from_utf8(output.stdout).expect("oracle stdout not UTF-8");
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    assert_eq!(
        lines.len(),
        inputs.len(),
        "seed={SEED:#x} oracle line count mismatch ({options:?}, {operation})"
    );
    lines
}

fn fmt_val(value: f64) -> String {
    if value.is_nan() {
        "N".into()
    } else {
        format!("{:016x}", value.to_bits())
    }
}

fn fmt_out(error: i32, constant: bool, first: f64, second: f64) -> String {
    format!(
        "O {error} {} {} {}",
        i32::from(constant),
        fmt_val(first),
        fmt_val(second)
    )
}

fn assert_error_kind(error: &Error, input: &[u8]) {
    if error.position == -1 {
        assert_eq!(
            error.kind,
            ErrorKind::DepthLimit,
            "seed={SEED:#x} expected DepthLimit for pos=-1, got {error:?}, hex={}",
            hex(input)
        );
    } else {
        assert!(
            error.position >= 1,
            "seed={SEED:#x} expected pos>=1 for syntax error, got {error:?}, hex={}",
            hex(input)
        );
        assert_eq!(
            error.kind,
            ErrorKind::Syntax,
            "seed={SEED:#x} expected Syntax for pos={}, got {error:?}, hex={}",
            error.position,
            hex(input)
        );
    }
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

fn eval_interp(options: CompileOptions, input: &[u8]) -> String {
    let res = match compile_bytes_with_options(input, &[], options) {
        Ok(compiled) => {
            let constant = compiled.is_constant();
            let first = compiled.eval();
            fmt_out(0, constant, first, first)
        }
        Err(error) => {
            assert_error_kind(&error, input);
            fmt_out(error.position, false, f64::NAN, f64::NAN)
        }
    };
    if options == CompileOptions::default() {
        let cb = match compile_bytes(input, &[]) {
            Ok(compiled) => {
                let constant = compiled.is_constant();
                let first = compiled.eval();
                fmt_out(0, constant, first, first)
            }
            Err(error) => {
                assert_error_kind(&error, input);
                fmt_out(error.position, false, f64::NAN, f64::NAN)
            }
        };
        assert_eq!(
            cb,
            res,
            "seed={SEED:#x} compile_bytes != compile_bytes_with_options(default), hex={}",
            hex(input)
        );
    }
    if let Ok(text) = std::str::from_utf8(input) {
        let cw = match compile_with_options(text, &[], options) {
            Ok(compiled) => {
                let constant = compiled.is_constant();
                let first = compiled.eval();
                fmt_out(0, constant, first, first)
            }
            Err(error) => {
                assert_error_kind(&error, input);
                fmt_out(error.position, false, f64::NAN, f64::NAN)
            }
        };
        assert_eq!(
            cw,
            res,
            "seed={SEED:#x} compile_with_options != compile_bytes_with_options, hex={}",
            hex(input)
        );
        if options == CompileOptions::default() {
            let cs = match compile(text, &[]) {
                Ok(compiled) => {
                    let constant = compiled.is_constant();
                    let first = compiled.eval();
                    fmt_out(0, constant, first, first)
                }
                Err(error) => {
                    assert_error_kind(&error, input);
                    fmt_out(error.position, false, f64::NAN, f64::NAN)
                }
            };
            assert_eq!(
                cs,
                res,
                "seed={SEED:#x} compile != compile_bytes_with_options(default), hex={}",
                hex(input)
            );
        }
    }
    res
}

fn eval_te_interp(input: &[u8]) -> String {
    let text = std::str::from_utf8(input).expect("te_interp pool must be valid UTF-8");
    match interp(text) {
        Ok(value) => fmt_out(0, false, value, value),
        Err(error) => {
            assert_error_kind(&error, input);
            fmt_out(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

fn eval_vars_ext(options: CompileOptions, input: &[u8]) -> String {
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
            fmt_out(0, constant, first, compiled.eval())
        }
        Err(error) => {
            assert_error_kind(&error, input);
            fmt_out(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

fn eval_shadow(options: CompileOptions, input: &[u8]) -> String {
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
            fmt_out(0, constant, first, compiled.eval())
        }
        Err(error) => {
            assert_error_kind(&error, input);
            fmt_out(error.position, false, f64::NAN, f64::NAN)
        }
    }
}

fn gen_number(rng: &mut Rng) -> String {
    match rng.below(10) {
        0 => "pi".into(),
        1 => "e".into(),
        2 => format!("0x{:X}", rng.next_u64() & 0xffff_ffff),
        3 => format!(
            "{}.{:03}e{}{}",
            rng.below(1000),
            rng.below(1000),
            if rng.bool() { "+" } else { "-" },
            rng.below(325)
        ),
        4 => "0".into(),
        5 => "0.0".into(),
        6 => "1".into(),
        7 => "2".into(),
        8 => format!(".{}", rng.below(1000)),
        _ => format!("{}", rng.below(1000)),
    }
}

fn gen_structured(rng: &mut Rng, depth: usize) -> String {
    if depth == 0 || rng.below(4) == 0 {
        return gen_number(rng);
    }
    match rng.below(14) {
        0 => format!("({})", gen_structured(rng, depth - 1)),
        1 => format!("(({}),{})", gen_structured(rng, depth - 1), gen_number(rng)),
        2 => {
            let mut prefix = String::new();
            for _ in 0..1 + rng.below(5) {
                prefix.push(match rng.below(3) {
                    0 => '+',
                    1 => '-',
                    _ => '!',
                });
            }
            format!("{prefix}{}", gen_structured(rng, depth - 1))
        }
        3 => format!(
            "{} {}",
            UNARY_BUILTINS[rng.below(UNARY_BUILTINS.len())],
            gen_structured(rng, depth - 1)
        ),
        4 => format!(
            "{}({})",
            UNARY_BUILTINS[rng.below(UNARY_BUILTINS.len())],
            gen_structured(rng, depth - 1)
        ),
        5 => format!("fac({})", gen_structured(rng, depth - 1)),
        6 => format!(
            "atan2({}, {})",
            gen_structured(rng, depth - 1),
            gen_structured(rng, depth - 1)
        ),
        7 => format!(
            "pow({}, {})",
            gen_structured(rng, depth - 1),
            gen_structured(rng, depth - 1)
        ),
        8 => format!(
            "ncr({}, {})",
            gen_structured(rng, depth - 1),
            gen_structured(rng, depth - 1)
        ),
        9 => format!(
            "npr({}, {})",
            gen_structured(rng, depth - 1),
            gen_structured(rng, depth - 1)
        ),
        10 => format!(
            "((!{})^-{})",
            gen_number(rng),
            gen_structured(rng, depth - 1)
        ),
        11 => format!("(({})+{})", gen_number(rng), gen_structured(rng, depth - 1)),
        _ => {
            let op = BINARY_OPS[rng.below(BINARY_OPS.len())];
            format!(
                "{} {op} {}",
                gen_structured(rng, depth - 1),
                gen_structured(rng, depth - 1)
            )
        }
    }
}

fn gen_vars_ext(rng: &mut Rng, depth: usize) -> String {
    if depth == 0 || rng.below(3) == 0 {
        if rng.bool() {
            return VAR_EXT_NAMES[rng.below(VAR_EXT_NAMES.len())].into();
        }
        return gen_number(rng);
    }
    match rng.below(6) {
        0 => {
            let (arity, name) = VAR_EXT_CALLS[rng.below(VAR_EXT_CALLS.len())];
            if arity == 0 {
                if rng.bool() {
                    format!("{name}()")
                } else {
                    name.into()
                }
            } else if arity == 1 && rng.bool() {
                format!("{name} {}", gen_vars_ext(rng, depth - 1))
            } else {
                let args: Vec<String> = (0..arity).map(|_| gen_vars_ext(rng, depth - 1)).collect();
                format!("{name}({})", args.join(","))
            }
        }
        1 => format!("({})", gen_vars_ext(rng, depth - 1)),
        2 => format!(
            "-{}^{}",
            gen_vars_ext(rng, depth - 1),
            gen_vars_ext(rng, depth - 1)
        ),
        3 => format!(
            "{}({})",
            UNARY_BUILTINS[rng.below(UNARY_BUILTINS.len())],
            gen_vars_ext(rng, depth - 1)
        ),
        4 => format!("!{}", gen_vars_ext(rng, depth - 1)),
        _ => {
            let op = BINARY_OPS[rng.below(BINARY_OPS.len())];
            format!(
                "{} {op} {}",
                gen_vars_ext(rng, depth - 1),
                gen_vars_ext(rng, depth - 1)
            )
        }
    }
}

fn gen_shadow(rng: &mut Rng, depth: usize) -> String {
    if depth == 0 || rng.below(3) == 0 {
        return match rng.below(5) {
            0 => "pi".into(),
            1 => "e".into(),
            _ => gen_number(rng),
        };
    }
    match rng.below(6) {
        0 => format!("sin({})", gen_shadow(rng, depth - 1)),
        1 => format!("log({})", gen_shadow(rng, depth - 1)),
        2 => format!(
            "pow({}, {})",
            gen_shadow(rng, depth - 1),
            gen_shadow(rng, depth - 1)
        ),
        3 => format!("cos({})", gen_shadow(rng, depth - 1)),
        4 => format!(
            "-{}^{}",
            gen_shadow(rng, depth - 1),
            gen_shadow(rng, depth - 1)
        ),
        _ => {
            let op = BINARY_OPS[rng.below(BINARY_OPS.len())];
            format!(
                "{} {op} {}",
                gen_shadow(rng, depth - 1),
                gen_shadow(rng, depth - 1)
            )
        }
    }
}

fn mutate_bytes(rng: &mut Rng, seed_expr: &[u8]) -> Vec<u8> {
    let mut bytes = seed_expr.to_vec();
    let alphabet = b"+-*/^%!=<>&|(),.0129abcdefABCDEFxX_ \t\n\r\x0b\x0c\x00\x7f\x80\xc3\xff";
    let ops = 1 + rng.below(4);
    for _ in 0..ops {
        if bytes.is_empty() {
            bytes.push(alphabet[rng.below(alphabet.len())]);
            continue;
        }
        let idx = rng.below(bytes.len());
        match rng.below(8) {
            0 => {
                // Single bit flip
                bytes[idx] ^= 1 << rng.below(8);
            }
            1 => {
                // Truncate (possibly to empty)
                let new_len = rng.below(bytes.len() + 1);
                bytes.truncate(new_len);
            }
            2 => {
                // Insert arbitrary byte from interesting alphabet or full range
                let b = if rng.bool() {
                    alphabet[rng.below(alphabet.len())]
                } else {
                    rng.byte()
                };
                bytes.insert(idx, b);
            }
            3 => {
                // Delete byte
                bytes.remove(idx);
            }
            4 => {
                // Replace with interesting byte (incl. NUL, high bytes, control chars)
                bytes[idx] = if rng.bool() {
                    alphabet[rng.below(alphabet.len())]
                } else {
                    rng.byte()
                };
            }
            5 => {
                // Swap two bytes
                let other = rng.below(bytes.len());
                bytes.swap(idx, other);
            }
            6 => {
                // Duplicate a slice (splice)
                let end = (idx + 1 + rng.below(8)).min(bytes.len());
                let chunk = bytes[idx..end].to_vec();
                let dst = rng.below(bytes.len() + 1);
                bytes.splice(dst..dst, chunk);
                if bytes.len() > 256 {
                    bytes.truncate(256);
                }
            }
            _ => {
                // Insert embedded NUL
                bytes.insert(idx, 0);
            }
        }
    }
    bytes
}

fn mutate_utf8(rng: &mut Rng, seed_expr: &str) -> String {
    let mut chars: Vec<char> = seed_expr.chars().collect();
    if chars.is_empty() {
        return " ".into();
    }
    let alphabet = "+-*/^%!=<>&|(),.0129abcdeEFxX_ \t\n\r#?\0";
    let alpha_len = alphabet.chars().count();
    let idx = rng.below(chars.len());
    match rng.below(4) {
        0 => {
            chars.remove(idx);
        }
        1 => {
            chars.insert(idx, alphabet.chars().nth(rng.below(alpha_len)).unwrap());
        }
        2 => {
            chars[idx] = alphabet.chars().nth(rng.below(alpha_len)).unwrap();
        }
        _ => {
            chars.truncate(idx);
        }
    }
    chars.into_iter().collect()
}

fn gen_numeric_and_tokens(rng: &mut Rng, idx: usize) -> Vec<u8> {
    match idx % 10 {
        0 => {
            // Very long decimal or trailing/leading dot
            let int_len = rng.below(60);
            let frac_len = rng.below(60);
            let mut s = String::new();
            for _ in 0..int_len {
                s.push(char::from(b'0' + rng.below(10) as u8));
            }
            if rng.bool() || int_len == 0 {
                s.push('.');
                for _ in 0..frac_len {
                    s.push(char::from(b'0' + rng.below(10) as u8));
                }
            }
            s.into_bytes()
        }
        1 => {
            // Extreme / malformed exponents
            let prefixes = ["0", "1", "9.5", ".5", "1.", "1234567890"];
            let exps = [
                "e",
                "E",
                "e+",
                "e-",
                "E+",
                "E-",
                "e0",
                "e-0",
                "e308",
                "e-308",
                "e309",
                "e-324",
                "e-325",
                "e999",
                "e-999",
                "e99999999",
                "e-99999999",
                "e100000000",
                "e-100000000",
                "e99999999999999999",
            ];
            format!(
                "{}{}",
                prefixes[rng.below(prefixes.len())],
                exps[rng.below(exps.len())]
            )
            .into_bytes()
        }
        2 => {
            // Hex forms (including long, mixed case, incomplete, followed by identifiers)
            let prefix = if rng.bool() { "0x" } else { "0X" };
            let len = rng.below(40);
            let mut s = String::from(prefix);
            for _ in 0..len {
                s.push(b"0123456789abcdefABCDEF"[rng.below(22)] as char);
            }
            if rng.below(4) == 0 {
                s.push(b"gGxX.+- "[rng.below(8)] as char);
            }
            s.into_bytes()
        }
        3 => {
            // Huge flat chain of 50..400 ops
            let count = 50 + rng.below(350);
            let op = ["+", "-", "*", "/", "%", "^", ",", "&&", "||", "<", "=="][rng.below(11)];
            let mut s = String::from("1");
            for _ in 0..count {
                s.push_str(op);
                s.push_str(&format!("{}", 1 + rng.below(5)));
            }
            s.into_bytes()
        }
        4 => {
            // Whitespace-only or empty
            let ws = [b' ', b'\t', b'\n', b'\r', 0x0b, 0x0c];
            let len = rng.below(16);
            (0..len).map(|_| ws[rng.below(ws.len())]).collect()
        }
        5 => {
            // Partial / invalid operator tokens
            let toks = [
                ".", "..", "0..", "1..2", "=", "==", "===", "!", "!=", "!==", "&", "&&", "&&&",
                "|", "||", "|||", "<", "<=", ">", ">=", "(", ")", ",", "()", "(,)", "1+", "+1",
                "1**2", "1^^2", "1//2", "1%%2", "0x", "0X", "0xg", "1e", "1e+", "1e-", "1e+e",
            ];
            let n = 1 + rng.below(4);
            let mut s = String::new();
            for _ in 0..n {
                s.push_str(toks[rng.below(toks.len())]);
            }
            s.into_bytes()
        }
        6 => {
            // Uppercase / underscore / mixed identifiers
            let idents = [
                "PI", "Pi", "E", "SIN", "COS", "LOG", "SQRT", "_pi", "pi_", "sin1", "sin_x", "a",
                "z", "Z", "A", "ln1", "fac0", "e1", "x0", "pow2",
            ];
            idents[rng.below(idents.len())].as_bytes().to_vec()
        }
        7 => {
            // Huge mantissa digits (> 320 digits)
            let len = 321 + rng.below(100);
            let mut s = String::with_capacity(len + 4);
            for _ in 0..len {
                s.push(char::from(b'0' + rng.below(10) as u8));
            }
            if rng.bool() {
                s.push_str("e-320");
            }
            s.into_bytes()
        }
        8 => {
            // Repeated unary prefixes
            let len = 1 + rng.below(120);
            let mut s = String::with_capacity(len + 8);
            for _ in 0..len {
                s.push(['+', '-', '!'][rng.below(3)]);
            }
            s.push_str(&format!("{}^{}", rng.below(5), rng.below(5)));
            s.into_bytes()
        }
        _ => {
            // Mixed decimal + optional dot + optional exponent
            let mut s = String::new();
            for _ in 0..rng.below(12) {
                s.push(char::from(b'0' + rng.below(10) as u8));
            }
            if rng.bool() {
                s.push('.');
                for _ in 0..rng.below(12) {
                    s.push(char::from(b'0' + rng.below(10) as u8));
                }
            }
            if rng.bool() {
                s.push(if rng.bool() { 'e' } else { 'E' });
                if rng.bool() {
                    s.push(if rng.bool() { '+' } else { '-' });
                }
                s.push_str(&rng.below(400).to_string());
            }
            s.into_bytes()
        }
    }
}

fn gen_deep_nesting(rng: &mut Rng, idx: usize) -> Vec<u8> {
    let depths = [508usize, 509, 510, 511, 512, 513, 514, 515, 600, 1500];
    let depth = depths[rng.below(depths.len())];
    match idx % 8 {
        0 => format!("{}1{}", "(".repeat(depth), ")".repeat(depth)).into_bytes(),
        1 => format!("{}1", "sin ".repeat(depth)).into_bytes(),
        2 => {
            let d = depth.min(600);
            let mut expr = String::from("1");
            for _ in 0..d {
                expr = format!("(1+{expr})");
            }
            expr.into_bytes()
        }
        3 => {
            let d = depth.min(600);
            let mut expr = String::from("1");
            for _ in 0..d {
                expr = format!("-(1+{expr})");
            }
            expr.into_bytes()
        }
        4 => {
            let d = depth.min(600);
            let mut expr = String::from("1");
            for _ in 0..d {
                expr = format!("pow(1,{expr})");
            }
            expr.into_bytes()
        }
        5 => {
            // Interleaved parens + suffixes
            let lead = 1 + rng.below(6);
            let mut expr = format!(
                "{}-(1))+1&&0&&3+{}1{}{}",
                "(".repeat(lead),
                "(".repeat(depth),
                ")".repeat(depth),
                ")".repeat(lead.saturating_sub(1)),
            );
            if rng.bool() {
                expr.push(')');
            }
            expr.into_bytes()
        }
        6 => {
            // Syntax error inside near-limit depth
            format!("{}+{}", "(".repeat(depth), ")".repeat(depth)).into_bytes()
        }
        _ => {
            // Embedded NUL before depth limit
            let mut bytes = format!("{}1{}", "(".repeat(depth), ")".repeat(depth)).into_bytes();
            let pos = rng.below(bytes.len());
            bytes.insert(pos, 0);
            bytes
        }
    }
}

fn check_pool(
    operation: &str,
    inputs: &[Vec<u8>],
    stats: &mut Stats,
    counter: fn(&mut Stats) -> &mut usize,
) {
    for options in MODES {
        let expected_lines = run_c(options, operation, inputs);
        for (idx, (input, expected)) in inputs.iter().zip(expected_lines.iter()).enumerate() {
            let start = Instant::now();
            let actual = match operation {
                "interp" => eval_interp(options, input),
                "vars_ext" => eval_vars_ext(options, input),
                "shadow" => eval_shadow(options, input),
                other => panic!("unexpected operation: {other}"),
            };
            let elapsed = start.elapsed();
            if elapsed > stats.max_input_time {
                stats.max_input_time = elapsed;
            }
            assert!(
                elapsed <= MAX_SINGLE_INPUT_TIME,
                "seed={SEED:#x} Rust hang ({elapsed:?} > {MAX_SINGLE_INPUT_TIME:?}) op={operation} options={options:?} idx={idx} hex={}",
                hex(input)
            );
            assert_eq!(
                &actual,
                expected,
                "seed={SEED:#x} divergence op={operation} options={options:?} idx={idx}\nhex={}\nlossy={}\nC={expected}\nRust={actual}",
                hex(input),
                String::from_utf8_lossy(input)
            );
            *counter(stats) += 1;
        }
    }
}

fn check_te_interp_pool(inputs: &[Vec<u8>], stats: &mut Stats) {
    let options = CompileOptions::default();
    let expected_lines = run_c(options, "te_interp", inputs);
    for (idx, (input, expected)) in inputs.iter().zip(expected_lines.iter()).enumerate() {
        let start = Instant::now();
        let actual = eval_te_interp(input);
        let elapsed = start.elapsed();
        if elapsed > stats.max_input_time {
            stats.max_input_time = elapsed;
        }
        assert!(
            elapsed <= MAX_SINGLE_INPUT_TIME,
            "seed={SEED:#x} Rust hang ({elapsed:?} > {MAX_SINGLE_INPUT_TIME:?}) op=te_interp idx={idx} hex={}",
            hex(input)
        );
        assert_eq!(
            &actual,
            expected,
            "seed={SEED:#x} divergence op=te_interp idx={idx}\nhex={}\nlossy={}\nC={expected}\nRust={actual}",
            hex(input),
            String::from_utf8_lossy(input)
        );
        stats.te_interp_direct += 1;
    }
}

#[test]
fn audit_differential_fuzz() {
    let handle = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let suite_start = Instant::now();
            let mut rng = Rng(SEED);
            let mut stats = Stats::default();

            // 1. Structured expressions (4,000 x 4 modes = 16,000 cases)
            let structured: Vec<Vec<u8>> = (0..4_000)
                .map(|_| gen_structured(&mut rng, 4).into_bytes())
                .collect();
            check_pool("interp", &structured, &mut stats, |s| &mut s.structured);

            // 2. Mutated byte inputs (4,000 x 4 modes = 16,000 cases)
            let mutated: Vec<Vec<u8>> = (0..4_000)
                .map(|idx| {
                    if idx < 10 {
                        // Always include empty and tiny edge inputs.
                        let base = [
                            b"".as_slice(),
                            b"\0",
                            b"\xff",
                            b"\x80",
                            b"(",
                            b")",
                            b".",
                            b"0x",
                            b"1e",
                            b"1+\0+2",
                        ][idx];
                        base.to_vec()
                    } else {
                        let base = &structured[idx % structured.len()];
                        mutate_bytes(&mut rng, base)
                    }
                })
                .collect();
            check_pool("interp", &mutated, &mut stats, |s| &mut s.mutated_bytes);

            // 3. Adversarial numerics & tokenization (2,500 x 4 modes = 10,000 cases)
            let numerics: Vec<Vec<u8>> = (0..2_500)
                .map(|idx| gen_numeric_and_tokens(&mut rng, idx))
                .collect();
            check_pool("interp", &numerics, &mut stats, |s| &mut s.numeric_and_tokens);

            // 4. Variables, functions & closures arities 0..7 pure/impure (3,000 x 4 modes = 12,000 cases)
            let vars_ext: Vec<Vec<u8>> = (0..3_000)
                .map(|idx| {
                    let expr = gen_vars_ext(&mut rng, 3).into_bytes();
                    if idx % 3 == 0 {
                        mutate_bytes(&mut rng, &expr)
                    } else {
                        expr
                    }
                })
                .collect();
            check_pool("vars_ext", &vars_ext, &mut stats, |s| &mut s.vars_ext);

            // 5. User-before-builtin shadowing (500 x 4 modes = 2,000 cases)
            let shadow: Vec<Vec<u8>> = (0..500)
                .map(|idx| {
                    let expr = gen_shadow(&mut rng, 3).into_bytes();
                    if idx % 4 == 0 {
                        mutate_bytes(&mut rng, &expr)
                    } else {
                        expr
                    }
                })
                .collect();
            check_pool("shadow", &shadow, &mut stats, |s| &mut s.shadow);

            // 6. Deep nesting & depth boundaries (500 x 4 modes = 2,000 cases)
            let deep: Vec<Vec<u8>> = (0..500)
                .map(|idx| gen_deep_nesting(&mut rng, idx))
                .collect();
            check_pool("interp", &deep, &mut stats, |s| &mut s.deep_nesting);

            // 7. Direct interp vs te_interp (4,000 valid-UTF-8 cases)
            let te_interp_inputs: Vec<Vec<u8>> = (0..4_000)
                .map(|idx| match idx % 4 {
                    0 => gen_structured(&mut rng, 4).into_bytes(),
                    1 => {
                        let base = gen_structured(&mut rng, 3);
                        mutate_utf8(&mut rng, &base).into_bytes()
                    }
                    2 => {
                        let bytes = gen_numeric_and_tokens(&mut rng, idx);
                        assert!(std::str::from_utf8(&bytes).is_ok());
                        bytes
                    }
                    _ => {
                        let d = [0usize, 10, 511, 512, 513][rng.below(5)];
                        format!("{}1{}", "(".repeat(d), ")".repeat(d)).into_bytes()
                    }
                })
                .collect();
            check_te_interp_pool(&te_interp_inputs, &mut stats);

            let total = stats.total();
            let total_skipped = stats.total_skipped();
            let attempted = total + total_skipped;
            println!(
                "audit_differential seed={SEED:#x} total={total} skipped={total_skipped} elapsed={:?} max_input={:?}",
                suite_start.elapsed(),
                stats.max_input_time
            );
            println!(
                "  categories: structured={} mutated_bytes={} numeric_and_tokens={} vars_ext={} shadow={} deep_nesting={} te_interp_direct={}",
                stats.structured,
                stats.mutated_bytes,
                stats.numeric_and_tokens,
                stats.vars_ext,
                stats.shadow,
                stats.deep_nesting,
                stats.te_interp_direct
            );
            println!(
                "  skips: non_utf8={} oracle={} other={}",
                stats.skipped_non_utf8, stats.skipped_oracle, stats.skipped_other
            );

            assert!(
                total >= MIN_TOTAL_CASES,
                "seed={SEED:#x} expected >= {MIN_TOTAL_CASES} cases, ran {total}"
            );
            for (reason, count) in [
                ("non_utf8", stats.skipped_non_utf8),
                ("oracle", stats.skipped_oracle),
                ("other", stats.skipped_other),
            ] {
                assert!(
                    count * 50 < attempted,
                    "seed={SEED:#x} skip reason {reason} exceeded 2% bound: {count}/{attempted}"
                );
            }
            assert_eq!(
                total_skipped, 0,
                "seed={SEED:#x} expected 0 skipped cases, got {total_skipped}"
            );
        })
        .expect("spawn 8 MiB fuzz thread");
    handle.join().expect("audit_differential_fuzz panicked");
}
