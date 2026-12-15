#![forbid(unsafe_code)]

use std::cell::Cell;
use tinyexpr_rs::{
    CompileOptions, ErrorKind, Expr, Variable, compile, compile_with_options, interp,
};

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 0.001, "{actual} != {expected}");
}
fn close_loose(actual: f64, expected: f64) {
    assert!(
        actual == expected || (actual - expected).abs() <= 1e-14 * expected.abs() + 1e-304,
        "{actual} != {expected}"
    );
}

#[test]
fn test_results() {
    let cases = [
        ("1", 1.0),
        ("1 ", 1.0),
        ("(1)", 1.0),
        ("pi", std::f64::consts::PI),
        ("atan(1)*4 - pi", 0.0),
        ("e", std::f64::consts::E),
        ("2+1", 3.0),
        ("(((2+(1))))", 3.0),
        ("3+2+4", 9.0),
        ("(3+2)+4", 9.0),
        ("3+(2+4)", 9.0),
        ("3*2*4", 24.0),
        ("(3*2)*4", 24.0),
        ("3*(2*4)", 24.0),
        ("3-2-4", -3.0),
        ("(3-2)-4", -3.0),
        ("3-(2-4)", 5.0),
        ("3/2/4", 0.375),
        ("(3/2)/4", 0.375),
        ("3/(2/4)", 6.0),
        ("(3*2/4)", 1.5),
        ("(3/2*4)", 6.0),
        ("3*(2/4)", 1.5),
        ("asin sin .5", 0.5),
        ("sin asin .5", 0.5),
        ("ln exp .5", 0.5),
        ("exp ln .5", 0.5),
        ("asin sin-.5", -0.5),
        ("asin sin-0.5", -0.5),
        ("asin sin -0.5", -0.5),
        ("asin (sin -0.5)", -0.5),
        ("asin (sin (-0.5))", -0.5),
        ("asin sin (-0.5)", -0.5),
        ("log10 1000", 3.0),
        ("log10 1e3", 3.0),
        ("log10(1000)", 3.0),
        ("log10(1e3)", 3.0),
        ("log10 1.0e3", 3.0),
        ("10^5*5e-5", 5.0),
        ("log 1000", 3.0),
        ("ln (e^10)", 10.0),
        ("100^.5+1", 11.0),
        ("100 ^.5+1", 11.0),
        ("100^+.5+1", 11.0),
        ("100^--.5+1", 11.0),
        ("100^---+-++---++-+-+-.5+1", 11.0),
        ("100^-.5+1", 1.1),
        ("100^---.5+1", 1.1),
        ("100^+---.5+1", 1.1),
        ("1e2^+---.5e0+1e0", 1.1),
        ("--(1e2^(+(-(-(-.5e0))))+1e0)", 1.1),
        ("sqrt 100 + 7", 17.0),
        ("sqrt 100 * 7", 70.0),
        ("sqrt (100 * 100)", 100.0),
        ("1,2", 2.0),
        ("1,2+1", 3.0),
        ("1+1,2+2,2+1", 3.0),
        ("1,2,3", 3.0),
        ("(1,2),3", 3.0),
        ("1,(2,3)", 3.0),
        ("-(1,(2,3))", -3.0),
        ("2^2", 4.0),
        ("pow(2,2)", 4.0),
        ("atan2(1,1)", std::f64::consts::FRAC_PI_4),
        ("atan2(1,2)", 0.4636),
        ("atan2(2,1)", 1.1071),
        ("atan2(3,4)", 0.6435),
        ("atan2(3+3,4*2)", 0.6435),
        ("atan2(3+3,(4*2))", 0.6435),
        ("atan2((3+3),4*2)", 0.6435),
        ("atan2((3+3),(4*2))", 0.6435),
    ];
    for (expression, expected) in cases {
        close(interp(expression).unwrap(), expected);
    }
    let natural = CompileOptions {
        natural_log: true,
        ..CompileOptions::default()
    };
    close(
        compile_with_options("log 1000", &[], natural)
            .unwrap()
            .eval(),
        6.9078,
    );
    close(
        compile_with_options("log e", &[], natural).unwrap().eval(),
        1.0,
    );
}

#[test]
fn test_nested_parenthesis_suffixes() {
    for (expression, expected) in [
        ("((1),2)", 2.0),
        ("((1)+2)", 3.0),
        ("((1)*2)", 2.0),
        ("((1)^2)", 1.0),
        ("((1),2)+3", 5.0),
        ("((1<2),3)", 3.0),
        ("((1),2)&&3", 1.0),
        ("sin cos 0.5", 0.5f64.cos().sin()),
    ] {
        close(interp(expression).unwrap(), expected);
    }
}

#[test]
fn test_syntax() {
    for (expression, position) in [
        ("", 1),
        ("1+", 2),
        ("1)", 2),
        ("(1", 2),
        ("1**1", 3),
        ("1*2(+4", 4),
        ("1*2(1+4", 4),
        ("a+5", 1),
        ("_a+5", 1),
        ("#a+5", 1),
        ("1^^5", 3),
        ("1**5", 3),
        ("sin(cos5", 8),
    ] {
        let error = interp(expression).unwrap_err();
        assert_eq!(error.position, position, "{expression}");
        assert_eq!(error.kind, ErrorKind::Syntax);
    }
}

#[test]
fn test_nans_and_infs() {
    for expression in [
        "0/0",
        "1%0",
        "1%(1%0)",
        "(1%0)%1",
        "fac(-1)",
        "ncr(2, 4)",
        "ncr(-2, 4)",
        "ncr(2, -4)",
        "npr(2, 4)",
        "npr(-2, 4)",
        "npr(2, -4)",
    ] {
        assert!(interp(expression).unwrap().is_nan(), "{expression}");
        assert!(compile(expression, &[]).unwrap().eval().is_nan());
    }
    for expression in [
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
    ] {
        let result = interp(expression).unwrap();
        assert!(!result.is_nan(), "{expression}");
        assert_eq!(result, result + 1.0);
    }
}

#[test]
fn test_variables() {
    let x = Cell::new(0.0);
    let y = Cell::new(2.0);
    let test = Cell::new(0.0);
    let bindings = [
        Variable::new("x", &x),
        Variable::new("y", &y),
        Variable::new("te_st", &test),
    ];
    let expr1 = compile("cos x + sin y", &bindings).unwrap();
    let expr2 = compile("x+x+x-y", &bindings).unwrap();
    let expr3 = compile("x*y^3", &bindings).unwrap();
    let expr4 = compile("te_st+5", &bindings).unwrap();
    for x_value in 0..5 {
        x.set(x_value as f64);
        close(expr1.eval(), (x_value as f64).cos() + 2.0f64.sin());
        close(expr2.eval(), 3.0 * x_value as f64 - 2.0);
        close(expr3.eval(), x_value as f64 * 8.0);
        test.set(x_value as f64);
        close(expr4.eval(), x_value as f64 + 5.0);
    }
    for expression in ["xx*y^3", "tes", "sinn x", "si x"] {
        assert!(compile(expression, &bindings).is_err());
    }
}

#[test]
fn test_functions() {
    let x = Cell::new(0.0);
    let y = Cell::new(0.0);
    let bindings = [Variable::new("x", &x), Variable::new("y", &y)];
    let mut x_value = -5.0;
    while x_value < 5.0 {
        x.set(x_value);
        for (expression, expected) in [
            ("abs x", x_value.abs()),
            ("acos x", x_value.acos()),
            ("asin x", x_value.asin()),
            ("atan x", x_value.atan()),
            ("ceil x", x_value.ceil()),
            ("cos x", x_value.cos()),
            ("cosh x", x_value.cosh()),
            ("exp x", x_value.exp()),
            ("floor x", x_value.floor()),
            ("ln x", x_value.ln()),
            ("log10 x", x_value.log10()),
            ("sin x", x_value.sin()),
            ("sinh x", x_value.sinh()),
            ("sqrt x", x_value.sqrt()),
            ("tan x", x_value.tan()),
            ("tanh x", x_value.tanh()),
        ] {
            if !expected.is_nan() {
                close(compile(expression, &bindings).unwrap().eval(), expected);
            }
        }
        let mut y_value = -2.0;
        while y_value < 2.0 {
            if x_value.abs() >= 0.01 {
                y.set(y_value);
                close(
                    compile("atan2(x,y)", &bindings).unwrap().eval(),
                    x_value.atan2(y_value),
                );
                let actual = compile("pow(x,y)", &bindings).unwrap().eval();
                let expected = x_value.powf(y_value);
                if !expected.is_nan() {
                    close(actual, expected);
                }
            }
            y_value += 0.2;
        }
        x_value += 0.2;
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

#[test]
fn test_dynamic() {
    let x = Cell::new(2.0);
    let f = Cell::new(5.0);
    let bindings = [
        Variable::new("x", &x),
        Variable::new("f", &f),
        Variable::function("sum0", 0, false, &sum0),
        Variable::function("sum1", 1, false, &sum1),
        Variable::function("sum2", 2, false, &sum),
        Variable::function("sum3", 3, false, &sum),
        Variable::function("sum4", 4, false, &sum),
        Variable::function("sum5", 5, false, &sum),
        Variable::function("sum6", 6, false, &sum),
        Variable::function("sum7", 7, false, &sum),
    ];
    for (expression, expected) in [
        ("x", 2.0),
        ("f+x", 7.0),
        ("x+x", 4.0),
        ("x+f", 7.0),
        ("f+f", 10.0),
        ("f+sum0", 11.0),
        ("sum0+sum0", 12.0),
        ("sum0()+sum0", 12.0),
        ("sum0+sum0()", 12.0),
        ("sum0()+(0)+sum0()", 12.0),
        ("sum1 sum0", 12.0),
        ("sum1(sum0)", 12.0),
        ("sum1 f", 10.0),
        ("sum1 x", 4.0),
        ("sum2 (sum0, x)", 8.0),
        ("sum3 (sum0, x, 2)", 10.0),
        ("sum2(2,3)", 5.0),
        ("sum3(2,3,4)", 9.0),
        ("sum4(2,3,4,5)", 14.0),
        ("sum5(2,3,4,5,6)", 20.0),
        ("sum6(2,3,4,5,6,7)", 27.0),
        ("sum7(2,3,4,5,6,7,8)", 35.0),
    ] {
        close(compile(expression, &bindings).unwrap().eval(), expected);
    }
}

#[test]
fn test_closure() {
    let extra = Cell::new(0.0);
    let c0 = |_: &[f64]| extra.get() + 6.0;
    let c1 = |args: &[f64]| extra.get() + args[0] * 2.0;
    let c2 = |args: &[f64]| extra.get() + args[0] + args[1];
    let cells = [5.0, 6.0, 7.0, 8.0, 9.0];
    let cell = |args: &[f64]| cells[args[0] as usize];
    let bindings = [
        Variable::function("c0", 0, false, &c0),
        Variable::function("c1", 1, false, &c1),
        Variable::function("c2", 2, false, &c2),
        Variable::function("cell", 1, false, &cell),
    ];
    for (expression, expected) in [("c0", 6.0), ("c1 4", 8.0), ("c2 (10, 20)", 30.0)] {
        let compiled = compile(expression, &bindings).unwrap();
        extra.set(0.0);
        close(compiled.eval(), expected);
        extra.set(10.0);
        close(compiled.eval(), expected + 10.0);
    }
    for (expression, expected) in [
        ("cell 0", 5.0),
        ("cell 1", 6.0),
        ("cell 0 + cell 1", 11.0),
        ("cell 1 * cell 3 + cell 4", 57.0),
    ] {
        close(compile(expression, &bindings).unwrap().eval(), expected);
    }
}

fn impure(args: &[f64]) -> f64 {
    args[0]
}
fn pure(args: &[f64]) -> f64 {
    args[0]
}

#[test]
fn test_optimize() {
    for (expression, expected) in [
        ("5+5", 10.0),
        ("pow(2,2)", 4.0),
        ("sqrt 100", 10.0),
        ("pi * 2", std::f64::consts::TAU),
    ] {
        let compiled = compile(expression, &[]).unwrap();
        assert!(compiled.is_constant());
        close(compiled.eval(), expected);
    }
    let impure_binding = [Variable::function("f", 1, false, &impure)];
    let compiled = compile("f(1+2)", &impure_binding).unwrap();
    assert!(!compiled.is_constant());
    assert!(matches!(compiled, Expr::Call { .. }));
    let pure_binding = [Variable::function("f", 1, true, &pure)];
    assert!(compile("f(1+2)", &pure_binding).unwrap().is_constant());
}

#[test]
fn test_pow() {
    let a = Cell::new(2.0);
    let b = Cell::new(3.0);
    let bindings = [Variable::new("a", &a), Variable::new("b", &b)];
    let default_cases = [
        ("2^3^4", "(2^3)^4"),
        ("-2^2", "(-2)^2"),
        ("--2^2", "2^2"),
        ("---2^2", "(-2)^2"),
        ("2^1.1^1.2^1.3", "((2^1.1)^1.2)^1.3"),
        ("-a^b", "(-a)^b"),
        ("-a^-b", "(-a)^(-b)"),
        ("2^-3^4", "(2^(-3))^4"),
        ("-2^-3^-4", "((-2)^(-3))^(-4)"),
    ];
    for (left, right) in default_cases {
        close(
            compile(left, &bindings).unwrap().eval(),
            compile(right, &bindings).unwrap().eval(),
        );
    }
    let right = CompileOptions {
        pow_from_right: true,
        ..CompileOptions::default()
    };
    let right_cases = [
        ("2^3^4", "2^(3^4)"),
        ("-2^2", "-(2^2)"),
        ("--2^2", "(2^2)"),
        ("---2^2", "-(2^2)"),
        ("-(2*1)^2", "-(2^2)"),
        ("2^1.1^1.2^1.3", "2^(1.1^(1.2^1.3))"),
        ("-a^b", "-(a^b)"),
        ("-a^-b", "-(a^-b)"),
        ("2^-3^4", "2^(-(3^4))"),
        ("-2^-3^-4", "-(2^(-(3^-4)))"),
    ];
    for (left, expected) in right_cases {
        close(
            compile_with_options(left, &bindings, right).unwrap().eval(),
            compile_with_options(expected, &bindings, right)
                .unwrap()
                .eval(),
        );
    }
}

#[test]
fn test_combinatorics() {
    for (expression, expected) in [
        ("fac(0)", 1.0),
        ("fac(0.2)", 1.0),
        ("fac(1)", 1.0),
        ("fac(2)", 2.0),
        ("fac(3)", 6.0),
        ("fac(4.8)", 24.0),
        ("fac(10)", 3628800.0),
        ("ncr(0,0)", 1.0),
        ("ncr(10,1)", 10.0),
        ("ncr(10,0)", 1.0),
        ("ncr(10,10)", 1.0),
        ("ncr(16,7)", 11440.0),
        ("ncr(16,9)", 11440.0),
        ("ncr(100,95)", 75287520.0),
        ("npr(0,0)", 1.0),
        ("npr(10,1)", 10.0),
        ("npr(10,0)", 1.0),
        ("npr(10,10)", 3628800.0),
        ("npr(20,5)", 1860480.0),
        ("npr(100,4)", 94109400.0),
    ] {
        close(interp(expression).unwrap(), expected);
    }
}

#[test]
fn test_logic() {
    for (expression, expected) in [
        ("1 && 1", 1.0),
        ("1 && 0", 0.0),
        ("0 && 1", 0.0),
        ("0 && 0", 0.0),
        ("1 || 1", 1.0),
        ("1 || 0", 1.0),
        ("0 || 1", 1.0),
        ("0 || 0", 0.0),
        ("!0", 1.0),
        ("!1", 0.0),
        ("!2", 0.0),
        ("!-2", 0.0),
        ("-!2", 0.0),
        ("!!0", 0.0),
        ("!!1", 1.0),
        ("!!2", 1.0),
        ("!!-2", 1.0),
        ("!-!2", 1.0),
        ("-!!2", -1.0),
        ("--!!2", 1.0),
        ("1 < 2", 1.0),
        ("2 < 2", 0.0),
        ("2 <= 2", 1.0),
        ("2 > 1", 1.0),
        ("2 > 2", 0.0),
        ("2 >= 2", 1.0),
        ("2 > -2", 1.0),
        ("-2 < 2", 1.0),
        ("0 == 0", 1.0),
        ("0 != 0", 0.0),
        ("2 == 2", 1.0),
        ("2 != 2", 0.0),
        ("2 == 3", 0.0),
        ("2 != 3", 1.0),
        ("2 == 2.0001", 0.0),
        ("2 != 2.0001", 1.0),
        ("1 < 2 && 2 < 3", 1.0),
        ("1 < 2 && 3 < 2", 0.0),
        ("2 < 1 && 2 < 3", 0.0),
        ("1 || 0 && 0", 1.0),
        ("0 && 0 || 1", 1.0),
        ("!1 == 0", 1.0),
        ("0 == 1 < 2", 0.0),
        ("1 == 1 < 2", 1.0),
        ("1 != 2 > 3", 1.0),
        ("1 < 1+1", 1.0),
        ("1 < 1*2", 1.0),
        ("1 < 2/2", 0.0),
        ("1 < 2^2", 1.0),
        ("5+5 < 4+10", 1.0),
        ("5+(5 < 4)+10", 15.0),
        ("5+(5 < 4+10)", 6.0),
        ("(5+5 < 4)+10", 10.0),
        ("5+!(5 < 4)+10", 16.0),
        ("5+!(5 < 4+10)", 5.0),
        ("!(5+5 < 4)+10", 11.0),
        ("!0^2", 1.0),
        ("!0^-1", 1.0),
        ("-!0^2", 1.0),
    ] {
        close(interp(expression).unwrap(), expected);
    }
}

#[test]
fn test_eager_arguments_and_deterministic_rust_order() {
    let order = std::cell::RefCell::new(Vec::new());
    let first = |_: &[f64]| {
        order.borrow_mut().push(1);
        1.0
    };
    let second = |_: &[f64]| {
        order.borrow_mut().push(2);
        1.0
    };
    let bindings = [
        Variable::function("first", 0, false, &first),
        Variable::function("second", 0, false, &second),
    ];
    close(compile("first + second", &bindings).unwrap().eval(), 2.0);
    assert_eq!(order.borrow().as_slice(), &[1, 2]);
}

#[test]
fn test_signed_zero_from_logical_negation() {
    assert_eq!(interp("-!2").unwrap().to_bits(), 0.0f64.to_bits());
    assert_eq!(interp("-!0").unwrap(), -1.0);
    assert_eq!(interp("-!!2").unwrap(), -1.0);
}

#[test]
fn test_depth() {
    for depth in [100, 400, 1000, 5000] {
        let expression = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
        let result = interp(&expression);
        if depth < 500 {
            close(result.unwrap(), 1.0);
        } else {
            assert_eq!(result.unwrap_err().kind, ErrorKind::DepthLimit);
        }
        let expression = format!("{}1", "sin ".repeat(depth));
        let result = interp(&expression);
        if depth < 500 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().position, -1);
        }
    }
}

#[test]
fn test_number() {
    let mut state = 1u64;
    let mut random = move |modulus: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) % modulus) as usize
    };
    for _ in 0..5000 {
        let mut expression = String::new();
        if random(8) == 0 {
            expression.push_str("0x");
            for _ in 0..1 + random(8) {
                expression.push(b"0123456789abcdefABCDEF"[random(22)] as char);
            }
            let expected = u64::from_str_radix(&expression[2..], 16).unwrap() as f64;
            close_loose(interp(&expression).unwrap(), expected);
        } else {
            let integer_digits = random(11);
            let fraction_digits = if integer_digits == 0 {
                1 + random(10)
            } else {
                random(11)
            };
            for _ in 0..integer_digits {
                expression.push(char::from(b'0' + random(10) as u8));
            }
            if fraction_digits > 0 || random(2) == 1 {
                expression.push('.');
                for _ in 0..fraction_digits {
                    expression.push(char::from(b'0' + random(10) as u8));
                }
            }
            if random(2) == 1 {
                expression.push(if random(2) == 0 { 'e' } else { 'E' });
                if random(2) == 1 {
                    expression.push(if random(2) == 0 { '+' } else { '-' });
                }
                expression.push_str(&random(320).to_string());
            }
            let expected = expression.parse::<f64>().unwrap();
            close_loose(interp(&expression).unwrap(), expected);
        }
    }
    for expression in ["1e", "1e+", "0x", "."] {
        assert!(interp(expression).is_err());
    }
}

#[test]
fn test_locale_independent_forms() {
    close(interp("1.5").unwrap(), 1.5);
    close(interp(".5").unwrap(), 0.5);
    close(interp("2.25+3.5").unwrap(), 5.75);
    close(interp("1e3").unwrap(), 1000.0);
    close(interp("1.5e-1").unwrap(), 0.15);
    close(interp("0x1F").unwrap(), 31.0);
    close(interp("1,5").unwrap(), 5.0);
}
