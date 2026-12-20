#![forbid(unsafe_code)]

mod common;
use common::{MODES, compare};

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
    ];
    let inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.as_bytes().to_vec()).collect();
    compare(CompileOptions::default(), "vars", &inputs);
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
    compare(
        CompileOptions {
            pow_from_right: true,
            natural_log: false,
        },
        "interp",
        &inputs,
    );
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
    compare(CompileOptions::default(), "interp", &inputs);
}

use tinyexpr_rs::CompileOptions;
