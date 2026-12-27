#![forbid(unsafe_code)]

mod common;
use common::{MODES, assert_error_kind, compare, run_c};
use std::cell::Cell;
use tinyexpr_rs::{
    CompileOptions, Variable, compile, compile_bytes, compile_bytes_with_options,
    compile_with_options, interp,
};

#[test]
fn differential_curated_expressions_all_modes() {
    let cases = [
        "",
        "1",
        "1 ",
        "(1)",
        "pi",
        "e",
        "atan(1)*4 - pi",
        "2+1",
        "3-2-4",
        "3-(2-4)",
        "3/2/4",
        "3/(2/4)",
        "asin sin .5",
        "sin asin .5",
        "ln exp .5",
        "exp ln .5",
        "log 1000",
        "log10 1e3",
        "ln (e^10)",
        "10^5*5e-5",
        "sqrt 100 + 7",
        "sqrt 100 * 7",
        "1,2",
        "1,2+1",
        "1+1,2+2,2+1",
        "-(1,(2,3))",
        "2^2",
        "pow(2,2)",
        "2^3^4",
        "-2^2",
        "--2^2",
        "---2^2",
        "2^1.1^1.2^1.3",
        "2^-3^4",
        "-2^-3^-4",
        "100^-.5+1",
        "100^--.5+1",
        "100^---+-++---++-+-+-.5+1",
        "atan2(3+3,(4*2))",
        "0/0",
        "1%0",
        "fac(-1)",
        "ncr(2,4)",
        "fac(10)",
        "ncr(16,7)",
        "npr(20,5)",
        "1 && 0",
        "0 || 1",
        "!0",
        "!!2",
        "-!!2",
        "2 <= 2",
        "2 != 3",
        "1 < 2 && 2 < 3",
        "0 == 1 < 2",
        "1 != 2 > 3",
        "5+!(5 < 4)+10",
        "!0^-1",
        "-!0^2",
        "1+",
        "1)",
        "(1",
        "1**1",
        "1*2(+4",
        "a+5",
        "_a+5",
        "#a+5",
        "1^^5",
        "sin(cos5",
        "((1),2)",
        "((1)+2)",
        "((1)*2)",
        "((1)^2)",
        "((1),2)+3",
        "((1<2),3)",
        "((1),2)&&3",
        "0x1F",
        "0x",
        ".5",
        "1.",
        "1.e2",
        "1e",
        "1e+",
        ".",
        "1e-320",
        "1e999",
        "0e999",
    ];
    let inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.as_bytes().to_vec()).collect();
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_variables_callbacks_closures_and_purity() {
    let cases = [
        "x",
        "y",
        "f+x",
        "cos x + sin y",
        "x+x+x-y",
        "x*y^3",
        "te_st+5",
        "xx*y^3",
        "tes",
        "sinn x",
        "sum0",
        "sum0()",
        "sum0+sum0()",
        "sum1 sum0",
        "sum1(sum0)",
        "sum1 f",
        "sum1 x",
        "sum2(sum0,x)",
        "sum3(sum0,x,2)",
        "sum4(2,3,4,5)",
        "sum5(2,3,4,5,6)",
        "sum6(2,3,4,5,6,7)",
        "sum7(2,3,4,5,6,7,8)",
        "c0",
        "c1 4",
        "c2(10,20)",
        "cell 0",
        "cell 1",
        "cell 0 + cell 1",
        "cell 1 * cell 3 + cell 4",
        "pure1(1+2)",
        "impure1(1+2)",
        "pure1",
        "impure1(2)",
        "-x^y",
        "-x^-y",
        "log(x)",
        "pure1(x)",
        "pure1(impure1(1+2))",
        "1+sum0",
        "1+impure1(2)",
        "pure1(1+2)+x",
        "sum1(x)+f+y",
    ];
    let mut inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.as_bytes().to_vec()).collect();
    inputs.extend([
        b"x+\xff".to_vec(),
        b"x\0+y".to_vec(),
        b"x+\0y".to_vec(),
    ]);
    for options in MODES {
        compare(options, "vars", &inputs);
    }
}

#[test]
fn differential_arbitrary_bytes_and_embedded_nul() {
    let inputs = vec![
        b"1+\xff".to_vec(),
        b"\xff".to_vec(),
        b"1\0+2".to_vec(),
        b"1+\0ignored".to_vec(),
        b"0x1\0x".to_vec(),
    ];
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_depth_boundaries() {
    let inputs: Vec<Vec<u8>> = [100, 400, 511, 512, 1000, 5000]
        .into_iter()
        .flat_map(|depth| {
            [
                format!("{}1{}", "(".repeat(depth), ")".repeat(depth)).into_bytes(),
                format!("{}1", "sin ".repeat(depth)).into_bytes(),
            ]
        })
        .collect();
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_pow_from_right_unary_inside_parentheses() {
    let inputs: Vec<Vec<u8>> = vec![b"((!12)^-3)".to_vec()];
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_depth_limit_with_interleaved_suffixes() {
    let expression = format!(
        "{}-(1))+1&&0&&3+{}1{}{}",
        "(".repeat(4),
        "(".repeat(510),
        ")".repeat(510),
        ")".repeat(3),
    );
    let inputs = vec![expression.into_bytes()];
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_all_24_builtins_and_smoke_grid() {
    let mut cases: Vec<String> = [
        // Remaining smoke.c results/pow/logic/combinatorics/nans/infs/syntax/locale cases
        "(((2+(1))))",
        "3+2+4",
        "(3+2)+4",
        "3+(2+4)",
        "(3+2+4)",
        "3*2*4",
        "(3*2)*4",
        "3*(2*4)",
        "(3*2*4)",
        "(3-2)-4",
        "(3-2-4)",
        "(3/2)/4",
        "(3/2/4)",
        "(3*2/4)",
        "(3/2*4)",
        "3*(2/4)",
        "asin sin-.5",
        "asin sin-0.5",
        "asin sin -0.5",
        "asin (sin -0.5)",
        "asin (sin (-0.5))",
        "asin sin (-0.5)",
        "(asin sin (-0.5))",
        "log10 1000",
        "log10(1000)",
        "log10(1e3)",
        "log10 1.0e3",
        "log e",
        "log (e^10)",
        "100^.5+1",
        "100 ^.5+1",
        "100^+.5+1",
        "100^---.5+1",
        "100^+---.5+1",
        "1e2^+---.5e0+1e0",
        "--(1e2^(+(-(-(-.5e0))))+1e0)",
        "sqrt (100 * 100)",
        "1,2,3",
        "(1,2),3",
        "1,(2,3)",
        "atan2(1,1)",
        "atan2(1,2)",
        "atan2(2,1)",
        "atan2(3,4)",
        "atan2(3+3,4*2)",
        "atan2((3+3),4*2)",
        "atan2((3+3),(4*2))",
        "-(2*1)^2",
        "1^0",
        "(1)^0",
        "-(2)^2",
        "(-2)^2",
        "(-1)^0",
        "(-5)^0",
        "(!0)^0",
        "(!!5)^0",
        "1*2(1+4",
        "1**5",
        "1%(1%0)",
        "(1%0)%1",
        "ncr(-2, 4)",
        "ncr(2, -4)",
        "npr(2, 4)",
        "npr(-2, 4)",
        "npr(2, -4)",
        "1/0",
        "log(0)",
        "pow(2,10000000)",
        "fac(300)",
        "ncr(300,100)",
        "ncr(300000,100)",
        "ncr(300000,100)*8",
        "npr(3,2)*ncr(300000,100)",
        "npr(100,90)",
        "npr(30,25)",
        "fac(0)",
        "fac(0.2)",
        "fac(1)",
        "fac(2)",
        "fac(3)",
        "fac(4.8)",
        "fac(20)",
        "fac(21)",
        "fac(170)",
        "fac(4294967295)",
        "fac(4294967296)",
        "ncr(0,0)",
        "ncr(10,1)",
        "ncr(10,0)",
        "ncr(10,10)",
        "ncr(16,9)",
        "ncr(66,33)",
        "ncr(100,95)",
        "ncr(4294967295,2)",
        "ncr(4294967296,2)",
        "npr(0,0)",
        "npr(10,1)",
        "npr(10,0)",
        "npr(10,10)",
        "npr(100,4)",
        "1 && 1",
        "0 && 1",
        "0 && 0",
        "1 || 1",
        "1 || 0",
        "0 || 0",
        "!1",
        "!2",
        "!-2",
        "-!2",
        "!!0",
        "!!1",
        "!!-2",
        "!-!2",
        "--!!2",
        "1 < 2",
        "2 < 2",
        "2 > 1",
        "2 > 2",
        "2 >= 2",
        "2 > -2",
        "-2 < 2",
        "0 == 0",
        "0 != 0",
        "2 == 2",
        "2 != 2",
        "2 == 3",
        "2 == 2.0001",
        "2 != 2.0001",
        "1 < 2 && 3 < 2",
        "2 < 1 && 2 < 3",
        "2 < 1 && 3 < 2",
        "1 < 2 || 2 < 3",
        "1 < 2 || 3 < 2",
        "2 < 1 || 2 < 3",
        "2 < 1 || 3 < 2",
        "1 == 1 < 2",
        "1 || 0 && 0",
        "1 || 1 && 0",
        "0 && 0 || 1",
        "!1 == 0",
        "1 < 1+1",
        "1 < 1*2",
        "1 < 2/2",
        "1 < 2^2",
        "5+5 < 4+10",
        "5+(5 < 4)+10",
        "5+(5 < 4+10)",
        "(5+5 < 4)+10",
        "5+!(5 < 4+10)",
        "!(5+5 < 4)+10",
        "!0^2",
        "1.5",
        "2.25+3.5",
        "1e3",
        "1.5e-1",
        "1,5",
        // Domain-boundary checks for all 24 builtins (including NaN/Inf)
        "abs(-3.5)",
        "acos(2)",
        "acos(-2)",
        "acos(0.5)",
        "asin(2)",
        "asin(-2)",
        "atan(0)",
        "atan2(-0.0, -1)",
        "ceil(-1.25)",
        "ceil(1.25)",
        "cos(0)",
        "cosh(1.5)",
        "e",
        "exp(2.5)",
        "floor(-1.25)",
        "floor(1.25)",
        "ln(-1)",
        "ln(0)",
        "log(-1)",
        "log10(-1)",
        "log10(0)",
        "pi",
        "pow(-2, 0.5)",
        "pow(0, -1)",
        "pow(0, 0)",
        "sin(1.25)",
        "sinh(1.5)",
        "sqrt(-1)",
        "tan(1.25)",
        "tanh(1.5)",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();

    // Full smoke.c test_functions grid (including NaN-producing arguments).
    let unary_builtins = [
        "abs", "acos", "asin", "atan", "ceil", "cos", "cosh", "exp", "floor", "ln", "log",
        "log10", "sin", "sinh", "sqrt", "tan", "tanh",
    ];
    let mut x = -5.0f64;
    while x < 5.0 {
        let xs = format!("{x:.17}");
        for func in unary_builtins {
            cases.push(format!("{func}({xs})"));
        }
        let mut y = -2.0f64;
        while y < 2.0 {
            let ys = format!("{y:.17}");
            cases.push(format!("atan2({xs},{ys})"));
            cases.push(format!("pow({xs},{ys})"));
            y += 0.2;
        }
        x += 0.2;
    }

    let inputs: Vec<Vec<u8>> = cases.into_iter().map(String::into_bytes).collect();
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn differential_public_entry_points_and_te_interp() {
    let cases = [
        "",
        "1",
        "2+2*2",
        "log 1000",
        "2^3^4",
        "-2^2",
        "0/0",
        "1/0",
        "sin(0.5)+cos(0.5)",
        "fac(10)",
        "1+",
        "1*2(+4",
        "a+5",
        &format!("{}1{}", "(".repeat(512), ")".repeat(512)),
    ];
    let inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.as_bytes().to_vec()).collect();
    compare(CompileOptions::default(), "te_interp", &inputs);

    let c_default = run_c(CompileOptions::default(), "interp", &inputs);
    for (case, expected) in cases.iter().zip(c_default) {
        let compiled_str = match compile(case, &[]) {
            Ok(expr) => {
                let v = expr.eval();
                let s = if v.is_nan() {
                    "N".to_owned()
                } else {
                    format!("{:016x}", v.to_bits())
                };
                format!("O 0 {} {s} {s}", i32::from(expr.is_constant()))
            }
            Err(error) => {
                assert_error_kind(&error);
                format!("O {} 0 N N", error.position)
            }
        };
        assert_eq!(compiled_str, expected, "compile mismatch for {case:?}");

        let compiled_b = match compile_bytes(case.as_bytes(), &[]) {
            Ok(expr) => {
                let v = expr.eval();
                let s = if v.is_nan() {
                    "N".to_owned()
                } else {
                    format!("{:016x}", v.to_bits())
                };
                format!("O 0 {} {s} {s}", i32::from(expr.is_constant()))
            }
            Err(error) => {
                assert_error_kind(&error);
                format!("O {} 0 N N", error.position)
            }
        };
        assert_eq!(compiled_b, expected, "compile_bytes mismatch for {case:?}");
    }

    for options in MODES {
        let c_mode = run_c(options, "interp", &inputs);
        for (case, expected) in cases.iter().zip(c_mode) {
            let actual = match compile_with_options(case, &[], options) {
                Ok(expr) => {
                    let v = expr.eval();
                    let s = if v.is_nan() {
                        "N".to_owned()
                    } else {
                        format!("{:016x}", v.to_bits())
                    };
                    format!("O 0 {} {s} {s}", i32::from(expr.is_constant()))
                }
                Err(error) => {
                    assert_error_kind(&error);
                    format!("O {} 0 N N", error.position)
                }
            };
            assert_eq!(
                actual, expected,
                "compile_with_options({options:?}) mismatch for {case:?}"
            );

            let actual_bytes = match compile_bytes_with_options(case.as_bytes(), &[], options) {
                Ok(expr) => {
                    let v = expr.eval();
                    let s = if v.is_nan() {
                        "N".to_owned()
                    } else {
                        format!("{:016x}", v.to_bits())
                    };
                    format!("O 0 {} {s} {s}", i32::from(expr.is_constant()))
                }
                Err(error) => {
                    assert_error_kind(&error);
                    format!("O {} 0 N N", error.position)
                }
            };
            assert_eq!(
                actual_bytes, expected,
                "compile_bytes_with_options({options:?}) mismatch for {case:?}"
            );
        }
    }

    // Verify interp on a direct variable-free expression and compile with bindings
    let x = Cell::new(3.0);
    let bindings = [Variable::new("x", &x)];
    assert_eq!(interp("2+3").unwrap().to_bits(), 5.0f64.to_bits());
    assert_eq!(
        compile("x*2", &bindings).unwrap().eval().to_bits(),
        6.0f64.to_bits()
    );
}

#[test]
fn differential_extended_arities_purity_edge_values_and_shadowing() {
    let ext_cases = [
        "x",
        "y",
        "z",
        "negz",
        "frac",
        "big",
        "nanv",
        "infv",
        "ninfv",
        "-x^y",
        "-x^-frac",
        "log(x)",
        "log(abs(y)+1)",
        "fac(big)",
        "ncr(big, 2)",
        "ncr(x, z)",
        "f0",
        "f0()",
        "f1(2)",
        "f2(2,3)",
        "f3(1,2,3)",
        "f4(1,2,3,4)",
        "f5(1,2,3,4,5)",
        "f6(1,2,3,4,5,6)",
        "f7(1,2,3,4,5,6,7)",
        "pf0",
        "pf0()",
        "pf1(2)",
        "pf2(2,3)",
        "pf3(1,2,3)",
        "pf4(1,2,3,4)",
        "pf5(1,2,3,4,5)",
        "pf6(1,2,3,4,5,6)",
        "pf7(1,2,3,4,5,6,7)",
        "cl0",
        "cl0()",
        "cl1(2)",
        "cl2(2,3)",
        "cl3(1,2,3)",
        "cl4(1,2,3,4)",
        "cl5(1,2,3,4,5)",
        "cl6(1,2,3,4,5,6)",
        "cl7(1,2,3,4,5,6,7)",
        "pcl0",
        "pcl0()",
        "pcl1(2)",
        "pcl2(2,3)",
        "pcl3(1,2,3)",
        "pcl4(1,2,3,4)",
        "pcl5(1,2,3,4,5)",
        "pcl6(1,2,3,4,5,6)",
        "pcl7(1,2,3,4,5,6,7)",
        "pf1(x)",
        "pf1(f1(2))",
        "pcl1(y)",
        "pcl1(cl1(2))",
        "pcl3(1,negz,z)",
        "f3(nanv,infv,ninfv)",
        "1+f0",
        "1+pf0",
        "1+cl0",
        "1+pcl0",
        "pf2(pcl0, cl0)",
        "pf7(x,y,z,negz,frac,1,2)",
        "cl7(x,y,z,negz,frac,1,2)",
        "pcl7(1,2,3,4,5,6,7)",
    ];
    let ext_inputs: Vec<Vec<u8>> = ext_cases
        .iter()
        .map(|case| case.as_bytes().to_vec())
        .collect();
    for options in MODES {
        compare(options, "vars_ext", &ext_inputs);
    }

    let shadow_cases = [
        "pi",
        "e",
        "pi+e",
        "sin 1",
        "sin pi",
        "log 100",
        "log(10+2)",
        "log e",
        "pow(5, 2)",
        "pow(pi, e)",
        "sin(log(pow(8, 3)))",
        "cos(pi)",
        "ln(2)",
        "-pi^e",
    ];
    let shadow_inputs: Vec<Vec<u8>> = shadow_cases
        .iter()
        .map(|case| case.as_bytes().to_vec())
        .collect();
    for options in MODES {
        compare(options, "shadow", &shadow_inputs);
    }
}

#[test]
fn differential_non_consecutive_depth_boundaries() {
    let handle = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut inputs = Vec::new();
            for depth in [509usize, 510, 511, 512, 513] {
                let mut expr = String::from("1");
                for _ in 0..depth {
                    expr = format!("(1+{expr})");
                }
                inputs.push(expr.into_bytes());

                let mut expr = String::from("1");
                for _ in 0..depth {
                    expr = format!("-(1+{expr})");
                }
                inputs.push(expr.into_bytes());

                let mut expr = String::from("1");
                for _ in 0..depth {
                    expr = format!("pow(1,{expr})");
                }
                inputs.push(expr.into_bytes());

                let mut expr = String::from("1");
                for _ in 0..depth {
                    expr = format!("sin(1+{expr})");
                }
                inputs.push(expr.into_bytes());

                let mut expr = format!("{}1)", "(".repeat(depth));
                for idx in 1..depth {
                    expr.push_str(&format!("+{idx})"));
                }
                inputs.push(expr.into_bytes());
            }
            for options in MODES {
                compare(options, "interp", &inputs);
            }
        })
        .expect("spawn 8 MiB test thread");
    handle.join().expect("non-consecutive depth test panicked");
}
