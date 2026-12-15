use std::cmp::Ordering;
use std::fmt;

fn negative_or_nan(value: f64) -> bool {
    !matches!(
        value.partial_cmp(&0.0),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

#[derive(Clone, Copy)]
pub enum Builtin<'a> {
    Add,
    Subtract,
    Multiply,
    Divide,
    Pow,
    Modulo,
    Negate,
    Comma,
    Greater,
    GreaterEq,
    Lower,
    LowerEq,
    Equal,
    NotEqual,
    LogicalAnd,
    LogicalOr,
    LogicalNot,
    LogicalNotNot,
    NegateLogicalNot,
    NegateLogicalNotNot,
    Abs,
    Acos,
    Asin,
    Atan,
    Atan2,
    Ceil,
    Cos,
    Cosh,
    E,
    Exp,
    Fac,
    Floor,
    Ln,
    Log(bool),
    Log10,
    Ncr,
    Npr,
    Pi,
    Sin,
    Sinh,
    Sqrt,
    Tan,
    Tanh,
    Custom(&'a dyn Fn(&[f64]) -> f64),
}

impl fmt::Debug for Builtin<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Pow => "^",
            Self::Modulo => "%",
            Self::Negate => "neg",
            Self::Comma => "comma",
            Self::Greater => ">",
            Self::GreaterEq => ">=",
            Self::Lower => "<",
            Self::LowerEq => "<=",
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::LogicalAnd => "&&",
            Self::LogicalOr => "||",
            Self::LogicalNot => "!",
            Self::LogicalNotNot => "!!",
            Self::NegateLogicalNot => "-!",
            Self::NegateLogicalNotNot => "-!!",
            Self::Abs => "abs",
            Self::Acos => "acos",
            Self::Asin => "asin",
            Self::Atan => "atan",
            Self::Atan2 => "atan2",
            Self::Ceil => "ceil",
            Self::Cos => "cos",
            Self::Cosh => "cosh",
            Self::E => "e",
            Self::Exp => "exp",
            Self::Fac => "fac",
            Self::Floor => "floor",
            Self::Ln => "ln",
            Self::Log(_) => "log",
            Self::Log10 => "log10",
            Self::Ncr => "ncr",
            Self::Npr => "npr",
            Self::Pi => "pi",
            Self::Sin => "sin",
            Self::Sinh => "sinh",
            Self::Sqrt => "sqrt",
            Self::Tan => "tan",
            Self::Tanh => "tanh",
            Self::Custom(_) => "custom",
        };
        formatter.write_str(name)
    }
}

impl Builtin<'_> {
    pub(crate) fn apply(&self, args: &[f64]) -> f64 {
        let a = args.first().copied().unwrap_or(f64::NAN);
        let b = args.get(1).copied().unwrap_or(f64::NAN);
        match self {
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => a / b,
            Self::Pow => a.powf(b),
            Self::Modulo => a % b,
            Self::Negate => -a,
            Self::Comma => b,
            Self::Greater => (a > b) as u8 as f64,
            Self::GreaterEq => (a >= b) as u8 as f64,
            Self::Lower => (a < b) as u8 as f64,
            Self::LowerEq => (a <= b) as u8 as f64,
            Self::Equal => (a == b) as u8 as f64,
            Self::NotEqual => (a != b) as u8 as f64,
            Self::LogicalAnd => (a != 0.0 && b != 0.0) as u8 as f64,
            Self::LogicalOr => (a != 0.0 || b != 0.0) as u8 as f64,
            Self::LogicalNot => (a == 0.0) as u8 as f64,
            Self::LogicalNotNot => (a != 0.0) as u8 as f64,
            // C negates the int-valued comparison before converting to double,
            // so false becomes +0.0 rather than IEEE -0.0.
            Self::NegateLogicalNot => (-((a == 0.0) as i32)) as f64,
            Self::NegateLogicalNotNot => (-((a != 0.0) as i32)) as f64,
            Self::Abs => a.abs(),
            Self::Acos => a.acos(),
            Self::Asin => a.asin(),
            Self::Atan => a.atan(),
            Self::Atan2 => a.atan2(b),
            Self::Ceil => a.ceil(),
            Self::Cos => a.cos(),
            Self::Cosh => a.cosh(),
            Self::E => std::f64::consts::E,
            Self::Exp => a.exp(),
            Self::Fac => fac(a),
            Self::Floor => a.floor(),
            Self::Ln => a.ln(),
            Self::Log(natural) => {
                if *natural {
                    a.ln()
                } else {
                    a.log10()
                }
            }
            Self::Log10 => a.log10(),
            Self::Ncr => ncr(a, b),
            Self::Npr => ncr(a, b) * fac(b),
            Self::Pi => std::f64::consts::PI,
            Self::Sin => a.sin(),
            Self::Sinh => a.sinh(),
            Self::Sqrt => a.sqrt(),
            Self::Tan => a.tan(),
            Self::Tanh => a.tanh(),
            Self::Custom(callback) => callback(args),
        }
    }
}

fn fac(value: f64) -> f64 {
    if negative_or_nan(value) {
        return f64::NAN;
    }
    if value > u32::MAX as f64 {
        return f64::INFINITY;
    }
    let upper = value as u32;
    let mut result = 1u64;
    for index in 1..=upper as u64 {
        let Some(next) = result.checked_mul(index) else {
            return f64::INFINITY;
        };
        result = next;
    }
    result as f64
}

fn ncr(n: f64, r: f64) -> f64 {
    if negative_or_nan(n) || negative_or_nan(r) || n < r {
        return f64::NAN;
    }
    if n > u32::MAX as f64 || r > u32::MAX as f64 {
        return f64::INFINITY;
    }
    let un = n as u64;
    let mut ur = r as u64;
    if ur > un / 2 {
        ur = un - ur;
    }
    let mut result = 1u64;
    for index in 1..=ur {
        let factor = un - ur + index;
        if result > u64::MAX / factor {
            return f64::INFINITY;
        }
        result *= factor;
        result /= index;
    }
    result as f64
}

pub(crate) fn find_builtin(name: &[u8], natural_log: bool) -> Option<(Builtin<'static>, u8)> {
    let builtin = match name {
        b"abs" => Builtin::Abs,
        b"acos" => Builtin::Acos,
        b"asin" => Builtin::Asin,
        b"atan" => Builtin::Atan,
        b"atan2" => Builtin::Atan2,
        b"ceil" => Builtin::Ceil,
        b"cos" => Builtin::Cos,
        b"cosh" => Builtin::Cosh,
        b"e" => Builtin::E,
        b"exp" => Builtin::Exp,
        b"fac" => Builtin::Fac,
        b"floor" => Builtin::Floor,
        b"ln" => Builtin::Ln,
        b"log" => Builtin::Log(natural_log),
        b"log10" => Builtin::Log10,
        b"ncr" => Builtin::Ncr,
        b"npr" => Builtin::Npr,
        b"pi" => Builtin::Pi,
        b"sin" => Builtin::Sin,
        b"sinh" => Builtin::Sinh,
        b"sqrt" => Builtin::Sqrt,
        b"tan" => Builtin::Tan,
        b"tanh" => Builtin::Tanh,
        b"pow" => return Some((Builtin::Pow, 2)),
        _ => return None,
    };
    let arity = match builtin {
        Builtin::E | Builtin::Pi => 0,
        Builtin::Atan2 | Builtin::Ncr | Builtin::Npr => 2,
        _ => 1,
    };
    Some((builtin, arity))
}
