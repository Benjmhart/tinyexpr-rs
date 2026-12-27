#![forbid(unsafe_code)]

mod common;
use common::{MODES, compare};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % 1000000
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

fn expression(rng: &mut Rng, depth: usize) -> String {
    if depth == 0 || rng.below(4) == 0 {
        return match rng.below(12) {
            0 => "pi".into(),
            1 => "e".into(),
            2 => format!("0x{:X}", rng.next()),
            3 => format!(
                "{}.{:03}e{}{}",
                rng.below(1000),
                rng.below(1000),
                if rng.below(2) == 0 { "+" } else { "-" },
                rng.below(320)
            ),
            4 => "0.0".into(),
            5 => "1".into(),
            6 => "2".into(),
            _ => format!("{}", rng.below(1000)),
        };
    }
    match rng.below(10) {
        0 => format!("({})", expression(rng, depth - 1)),
        1 => format!("-{}", expression(rng, depth - 1)),
        2 => format!("!{}", expression(rng, depth - 1)),
        3 => format!("sin {}", expression(rng, depth - 1)),
        4 => format!("cos {}", expression(rng, depth - 1)),
        5 => format!("sqrt {}", expression(rng, depth - 1)),
        6 => format!("log {}", expression(rng, depth - 1)),
        7 => format!(
            "atan2({}, {})",
            expression(rng, depth - 1),
            expression(rng, depth - 1)
        ),
        8 => format!(
            "pow({}, {})",
            expression(rng, depth - 1),
            expression(rng, depth - 1)
        ),
        _ => {
            let operator = [
                "+", "-", "*", "/", "%", "^", "==", "!=", "<", "<=", ">", ">=", "&&", "||", ",",
            ][rng.below(15)];
            format!(
                "{} {} {}",
                expression(rng, depth - 1),
                operator,
                expression(rng, depth - 1)
            )
        }
    }
}

fn mutate(rng: &mut Rng, input: &str) -> String {
    let mut chars: Vec<char> = input.chars().collect();
    if chars.is_empty() {
        return "x".into();
    }
    let alphabet = "+-*/^%!=<>&|(),.0129abcde_x ";
    let index = rng.below(chars.len());
    match rng.below(4) {
        0 => {
            chars.remove(index);
        }
        1 => {
            let value = alphabet
                .chars()
                .nth(rng.below(alphabet.chars().count()))
                .unwrap();
            chars.insert(index, value);
        }
        2 => {
            chars[index] = alphabet
                .chars()
                .nth(rng.below(alphabet.chars().count()))
                .unwrap()
        }
        _ => chars.truncate(index),
    }
    chars.into_iter().collect()
}

#[test]
fn property_5000_numeric_forms_match_all_c_modes() {
    let mut rng = Rng(1);
    let inputs: Vec<Vec<u8>> = (0..5000)
        .map(|_| {
            let mut expression = String::new();
            if rng.below(8) == 0 {
                expression.push_str("0x");
                for _ in 0..1 + rng.below(8) {
                    expression.push(b"0123456789abcdefABCDEF"[rng.below(22)] as char);
                }
            } else {
                let integer_digits = rng.below(11);
                let fraction_digits = if integer_digits == 0 {
                    1 + rng.below(10)
                } else {
                    rng.below(11)
                };
                for _ in 0..integer_digits {
                    expression.push(char::from(b'0' + rng.below(10) as u8));
                }
                if fraction_digits > 0 || rng.below(2) == 1 {
                    expression.push('.');
                    for _ in 0..fraction_digits {
                        expression.push(char::from(b'0' + rng.below(10) as u8));
                    }
                }
                if rng.below(2) == 1 {
                    expression.push(if rng.below(2) == 0 { 'e' } else { 'E' });
                    if rng.below(2) == 1 {
                        expression.push(if rng.below(2) == 0 { '+' } else { '-' });
                    }
                    expression.push_str(&rng.below(320).to_string());
                }
            }
            expression.into_bytes()
        })
        .collect();
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn property_structured_expressions_and_mutations_match() {
    let mut rng = Rng(0x5eed_6d22_33ce);
    let mut inputs: Vec<Vec<u8>> = (0..500)
        .map(|_| expression(&mut rng, 4).into_bytes())
        .collect();
    inputs.extend((0..500).map(|_| {
        let generated = expression(&mut rng, 4);
        mutate(&mut rng, &generated).into_bytes()
    }));
    for options in MODES {
        compare(options, "interp", &inputs);
    }
}

#[test]
fn property_generated_variable_expressions_match() {
    let mut rng = Rng(0xc150_6d22_33ce);
    let names = [
        "x", "y", "f", "te_st", "sum0", "sum1", "sum2", "sum3", "sum4", "sum5", "sum6", "sum7",
        "pure1", "impure1", "c0", "c1", "c2", "cell",
    ];
    let inputs: Vec<Vec<u8>> = (0..400)
        .map(|_| {
            let left = expression(&mut rng, 2);
            let right = expression(&mut rng, 2);
            let variable = names[rng.below(names.len())];
            let call = match variable {
                "sum1" | "c1" | "pure1" | "impure1" => format!("{variable} ({left})"),
                "sum2" | "c2" => format!("{variable}({left}, {right})"),
                "sum3" => format!("sum3({left}, {right}, x)"),
                "sum4" => format!("sum4({left}, {right}, x, y)"),
                "sum5" => format!("sum5({left}, {right}, x, y, f)"),
                "sum6" => format!("sum6({left}, {right}, x, y, f, te_st)"),
                "sum7" => format!("sum7({left}, {right}, x, y, f, te_st, sum0)"),
                "cell" => format!("cell {}", rng.below(5)),
                _ => variable.into(),
            };
            format!("{call} + {right}").into_bytes()
        })
        .collect();
    for options in MODES {
        compare(options, "vars", &inputs);
    }
}
