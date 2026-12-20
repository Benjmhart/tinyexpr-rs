use crate::builtin::find_builtin;
use crate::{Binding, Builtin, Expr, Variable};
use std::cell::Cell;
use std::error::Error as StdError;
use std::fmt;

pub const TE_MAX_DEPTH: usize = 512;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CompileOptions {
    pub pow_from_right: bool,
    pub natural_log: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    Syntax,
    DepthLimit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Error {
    pub position: i32,
    pub kind: ErrorKind,
}
impl Error {
    fn syntax(position: usize) -> Self {
        let position = if position == 0 { 1 } else { position as i32 };
        Self {
            position,
            kind: ErrorKind::Syntax,
        }
    }
    fn depth() -> Self {
        Self {
            position: -1,
            kind: ErrorKind::DepthLimit,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "tinyexpr {:?} error at position {}",
            self.kind, self.position
        )
    }
}
impl StdError for Error {}

#[derive(Clone, Copy)]
enum Token<'a> {
    Null,
    Error,
    End,
    Sep,
    Open,
    Close,
    Number(f64),
    Variable(&'a Cell<f64>),
    Infix(Builtin<'static>),
    Call(Builtin<'a>, u8, bool),
}

struct State<'a, 'b> {
    input: &'a [u8],
    pos: usize,
    token: Token<'b>,
    variables: &'b [Variable<'b>],
    options: CompileOptions,
    applied_unary: bool,
    depth: usize,
}

impl<'a, 'b> State<'a, 'b> {
    fn new(input: &'a [u8], variables: &'b [Variable<'b>], options: CompileOptions) -> Self {
        Self {
            input,
            pos: 0,
            token: Token::Null,
            variables,
            options,
            applied_unary: false,
            depth: 0,
        }
    }
    fn error(&self) -> Error {
        Error::syntax(self.pos)
    }

    fn next_token(&mut self) {
        self.token = Token::Null;
        loop {
            if self.pos >= self.input.len() {
                self.token = Token::End;
                return;
            }
            let byte = self.input[self.pos];
            if byte.is_ascii_digit() || byte == b'.' {
                let value = self.parse_number();
                self.token = value.map_or(Token::Error, Token::Number);
                return;
            }
            if byte.is_ascii_alphabetic() {
                let start = self.pos;
                self.pos += 1;
                while self.pos < self.input.len()
                    && (self.input[self.pos].is_ascii_alphanumeric()
                        || self.input[self.pos] == b'_')
                {
                    self.pos += 1;
                }
                let name = &self.input[start..self.pos];
                if let Some(variable) = self
                    .variables
                    .iter()
                    .find(|variable| variable.name.as_bytes() == name)
                {
                    self.token = match variable.binding {
                        Binding::Variable(value) => Token::Variable(value),
                        Binding::Function {
                            arity,
                            pure,
                            callback,
                        } => Token::Call(Builtin::Custom(callback), arity, pure),
                    };
                } else if let Some((builtin, arity)) = find_builtin(name, self.options.natural_log)
                {
                    self.token = Token::Call(builtin, arity, true);
                } else {
                    self.token = Token::Error;
                }
                return;
            }
            self.pos += 1;
            self.token = match byte {
                b'+' => Token::Infix(Builtin::Add),
                b'-' => Token::Infix(Builtin::Subtract),
                b'*' => Token::Infix(Builtin::Multiply),
                b'/' => Token::Infix(Builtin::Divide),
                b'^' => Token::Infix(Builtin::Pow),
                b'%' => Token::Infix(Builtin::Modulo),
                b'!' => {
                    if self.input.get(self.pos) == Some(&b'=') {
                        self.pos += 1;
                        Token::Infix(Builtin::NotEqual)
                    } else {
                        Token::Infix(Builtin::LogicalNot)
                    }
                }
                b'=' => {
                    if self.input.get(self.pos) == Some(&b'=') {
                        self.pos += 1;
                        Token::Infix(Builtin::Equal)
                    } else {
                        Token::Error
                    }
                }
                b'<' => {
                    if self.input.get(self.pos) == Some(&b'=') {
                        self.pos += 1;
                        Token::Infix(Builtin::LowerEq)
                    } else {
                        Token::Infix(Builtin::Lower)
                    }
                }
                b'>' => {
                    if self.input.get(self.pos) == Some(&b'=') {
                        self.pos += 1;
                        Token::Infix(Builtin::GreaterEq)
                    } else {
                        Token::Infix(Builtin::Greater)
                    }
                }
                b'&' => {
                    if self.input.get(self.pos) == Some(&b'&') {
                        self.pos += 1;
                        Token::Infix(Builtin::LogicalAnd)
                    } else {
                        Token::Error
                    }
                }
                b'|' => {
                    if self.input.get(self.pos) == Some(&b'|') {
                        self.pos += 1;
                        Token::Infix(Builtin::LogicalOr)
                    } else {
                        Token::Error
                    }
                }
                b'(' => Token::Open,
                b')' => Token::Close,
                b',' => Token::Sep,
                b' ' | b'\t' | b'\n' | b'\r' => {
                    self.token = Token::Null;
                    continue;
                }
                _ => Token::Error,
            };
            return;
        }
    }

    fn parse_number(&mut self) -> Option<f64> {
        let mut cursor = self.pos;
        let mut value = 0.0;
        if self.input.get(cursor) == Some(&b'0')
            && matches!(self.input.get(cursor + 1), Some(b'x' | b'X'))
            && self
                .input
                .get(cursor + 2)
                .is_some_and(u8::is_ascii_hexdigit)
        {
            cursor += 2;
            while let Some(byte) = self
                .input
                .get(cursor)
                .copied()
                .filter(u8::is_ascii_hexdigit)
            {
                let digit = match byte {
                    b'0'..=b'9' => byte - b'0',
                    b'a'..=b'f' => byte - b'a' + 10,
                    _ => byte - b'A' + 10,
                };
                value = value * 16.0 + digit as f64;
                cursor += 1;
            }
            self.pos = cursor;
            return Some(value);
        }
        let mut exponent = 0i32;
        let mut digits = 0usize;
        while let Some(digit @ b'0'..=b'9') = self.input.get(cursor).copied() {
            value = value * 10.0 + (digit - b'0') as f64;
            cursor += 1;
            digits += 1;
        }
        if self.input.get(cursor) == Some(&b'.') {
            cursor += 1;
            while let Some(digit @ b'0'..=b'9') = self.input.get(cursor).copied() {
                value = value * 10.0 + (digit - b'0') as f64;
                cursor += 1;
                digits += 1;
                exponent -= 1;
            }
        }
        if digits == 0 {
            return None;
        }
        if matches!(self.input.get(cursor), Some(b'e' | b'E')) {
            let mut end = cursor + 1;
            let mut sign = 1;
            if self.input.get(end) == Some(&b'+') {
                end += 1;
            } else if self.input.get(end) == Some(&b'-') {
                sign = -1;
                end += 1;
            }
            if self.input.get(end).is_some_and(u8::is_ascii_digit) {
                let mut parsed = 0i32;
                while let Some(digit @ b'0'..=b'9') = self.input.get(end).copied() {
                    if parsed < 100000000 {
                        parsed = parsed * 10 + (digit - b'0') as i32;
                    }
                    end += 1;
                }
                exponent += sign * parsed;
                cursor = end;
            }
        }
        if exponent != 0 && value != 0.0 {
            value *= 10.0f64.powf(exponent as f64);
        }
        self.pos = cursor;
        Some(value)
    }

    fn base(&mut self) -> Result<Expr<'b>, Error> {
        if self.depth >= TE_MAX_DEPTH {
            return Err(Error::depth());
        }
        self.depth += 1;
        let result = self.base_impl();
        self.depth -= 1;
        result
    }

    fn base_impl(&mut self) -> Result<Expr<'b>, Error> {
        match self.token {
            Token::Number(value) => {
                self.next_token();
                Ok(Expr::Constant(value))
            }
            Token::Variable(value) => {
                self.next_token();
                Ok(Expr::Variable(value))
            }
            Token::Call(callable, 0, pure) => {
                self.next_token();
                if matches!(self.token, Token::Open) {
                    self.next_token();
                    if !matches!(self.token, Token::Close) {
                        return Err(self.error());
                    }
                    self.next_token();
                }
                Ok(Expr::call(callable, Vec::new(), pure))
            }
            Token::Call(callable, 1, pure) => {
                let mut calls = vec![(callable, pure)];
                self.next_token();
                let mut extra_depth = 0;
                while let Token::Call(callable, 1, pure) = self.token {
                    if self.depth >= TE_MAX_DEPTH {
                        self.depth -= extra_depth;
                        return Err(Error::depth());
                    }
                    self.depth += 1;
                    extra_depth += 1;
                    calls.push((callable, pure));
                    self.next_token();
                }
                let argument = self.power();
                self.depth -= extra_depth;
                let mut result = argument?;
                for (callable, pure) in calls.into_iter().rev() {
                    result = Expr::call(callable, vec![result], pure);
                }
                Ok(result)
            }
            Token::Call(callable, arity, pure) => {
                self.next_token();
                if !matches!(self.token, Token::Open) {
                    return Err(self.error());
                }
                let mut args = Vec::with_capacity(arity as usize);
                for index in 0..arity {
                    self.next_token();
                    args.push(self.expr()?);
                    if index + 1 < arity && !matches!(self.token, Token::Sep) {
                        return Err(self.error());
                    }
                }
                if !matches!(self.token, Token::Close) {
                    return Err(self.error());
                }
                self.next_token();
                Ok(Expr::call(callable, args, pure))
            }
            Token::Open => {
                let mut closing = 1;
                let mut extra_depth = 0;
                self.next_token();
                while matches!(self.token, Token::Open) {
                    if self.depth >= TE_MAX_DEPTH {
                        self.depth -= extra_depth;
                        return Err(Error::depth());
                    }
                    self.depth += 1;
                    extra_depth += 1;
                    closing += 1;
                    self.next_token();
                }
                let result = self.list();
                let mut result = match result {
                    Ok(result) => {
                        self.applied_unary = false;
                        result
                    }
                    Err(error) => {
                        self.depth -= extra_depth;
                        return Err(error);
                    }
                };
                for index in 0..closing {
                    if !matches!(self.token, Token::Close) {
                        self.depth -= extra_depth.saturating_sub(index);
                        return Err(self.error());
                    }
                    self.next_token();
                    if index < extra_depth {
                        self.depth -= 1;
                    }
                    if index + 1 < closing {
                        result = match self.list_suffix(result) {
                            Ok(result) => result,
                            Err(error) => {
                                self.depth -= extra_depth.saturating_sub(index + 1);
                                return Err(error);
                            }
                        };
                    }
                }
                Ok(result)
            }
            _ => Err(self.error()),
        }
    }

    fn power(&mut self) -> Result<Expr<'b>, Error> {
        let mut sign = 1;
        while is_infix(self.token, Builtin::Add) || is_infix(self.token, Builtin::Subtract) {
            if is_infix(self.token, Builtin::Subtract) {
                sign = -sign;
            }
            self.next_token();
        }
        let mut logical = 0;
        while is_infix(self.token, Builtin::Add)
            || is_infix(self.token, Builtin::Subtract)
            || is_infix(self.token, Builtin::LogicalNot)
        {
            if is_infix(self.token, Builtin::LogicalNot) {
                logical = if logical == 0 { -1 } else { -logical };
            }
            self.next_token();
        }
        let base = self.base()?;
        let result = if sign == 1 {
            match logical {
                0 => base,
                -1 => Expr::call(Builtin::LogicalNot, vec![base], true),
                _ => Expr::call(Builtin::LogicalNotNot, vec![base], true),
            }
        } else {
            match logical {
                0 => Expr::call(Builtin::Negate, vec![base], true),
                -1 => Expr::call(Builtin::NegateLogicalNot, vec![base], true),
                _ => Expr::call(Builtin::NegateLogicalNotNot, vec![base], true),
            }
        };
        self.applied_unary = sign != 1 || logical != 0;
        Ok(result)
    }

    fn factor(&mut self) -> Result<Expr<'b>, Error> {
        if self.options.pow_from_right {
            return self.factor_right();
        }
        let mut result = self.power()?;
        while is_infix(self.token, Builtin::Pow) {
            self.next_token();
            let right = self.power()?;
            result = Expr::call(Builtin::Pow, vec![result, right], true);
        }
        Ok(result)
    }

    fn factor_right(&mut self) -> Result<Expr<'b>, Error> {
        let mut operands = Vec::new();
        let first = self.power()?;
        let (base, unary) = take_unary(first, self.applied_unary);
        operands.push((base, unary));
        while is_infix(self.token, Builtin::Pow) {
            self.next_token();
            let operand = self.power()?;
            let (base, unary) = take_unary(operand, self.applied_unary);
            operands.push((base, unary));
        }
        Ok(fold_right(operands))
    }

    fn term(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.factor()?;
        loop {
            let callable = if is_infix(self.token, Builtin::Multiply) {
                Builtin::Multiply
            } else if is_infix(self.token, Builtin::Divide) {
                Builtin::Divide
            } else if is_infix(self.token, Builtin::Modulo) {
                Builtin::Modulo
            } else {
                break;
            };
            self.next_token();
            let right = self.factor()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn sum_expr(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.term()?;
        loop {
            let callable = if is_infix(self.token, Builtin::Add) {
                Builtin::Add
            } else if is_infix(self.token, Builtin::Subtract) {
                Builtin::Subtract
            } else {
                break;
            };
            self.next_token();
            let right = self.term()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn rel_expr(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.sum_expr()?;
        loop {
            let callable = if is_infix(self.token, Builtin::Greater) {
                Builtin::Greater
            } else if is_infix(self.token, Builtin::GreaterEq) {
                Builtin::GreaterEq
            } else if is_infix(self.token, Builtin::Lower) {
                Builtin::Lower
            } else if is_infix(self.token, Builtin::LowerEq) {
                Builtin::LowerEq
            } else {
                break;
            };
            self.next_token();
            let right = self.sum_expr()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn eq_expr(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.rel_expr()?;
        loop {
            let callable = if is_infix(self.token, Builtin::Equal) {
                Builtin::Equal
            } else if is_infix(self.token, Builtin::NotEqual) {
                Builtin::NotEqual
            } else {
                break;
            };
            self.next_token();
            let right = self.rel_expr()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn and_expr(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.eq_expr()?;
        while is_infix(self.token, Builtin::LogicalAnd) {
            self.next_token();
            let right = self.eq_expr()?;
            result = Expr::call(Builtin::LogicalAnd, vec![result, right], true);
        }
        Ok(result)
    }

    fn expr(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.and_expr()?;
        while is_infix(self.token, Builtin::LogicalOr) {
            self.next_token();
            let right = self.and_expr()?;
            result = Expr::call(Builtin::LogicalOr, vec![result, right], true);
        }
        Ok(result)
    }

    fn list(&mut self) -> Result<Expr<'b>, Error> {
        let mut result = self.expr()?;
        while matches!(self.token, Token::Sep) {
            self.next_token();
            let right = self.expr()?;
            result = Expr::call(Builtin::Comma, vec![result, right], true);
        }
        Ok(result)
    }

    // Continue every grammar level after an optimized run of opening parentheses.
    // This is equivalent to unwinding the corresponding recursive base() calls.
    fn factor_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        if self.options.pow_from_right {
            let (base, unary) = take_unary(result, self.applied_unary);
            let mut operands = vec![(base, unary)];
            while is_infix(self.token, Builtin::Pow) {
                self.next_token();
                let operand = self.power()?;
                let (base, unary) = take_unary(operand, self.applied_unary);
                operands.push((base, unary));
            }
            return Ok(fold_right(operands));
        }
        while is_infix(self.token, Builtin::Pow) {
            self.next_token();
            let right = self.power()?;
            result = Expr::call(Builtin::Pow, vec![result, right], true);
        }
        Ok(result)
    }

    fn term_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.factor_suffix(result)?;
        loop {
            let callable = if is_infix(self.token, Builtin::Multiply) {
                Builtin::Multiply
            } else if is_infix(self.token, Builtin::Divide) {
                Builtin::Divide
            } else if is_infix(self.token, Builtin::Modulo) {
                Builtin::Modulo
            } else {
                break;
            };
            self.next_token();
            let right = self.factor()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn sum_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.term_suffix(result)?;
        loop {
            let callable = if is_infix(self.token, Builtin::Add) {
                Builtin::Add
            } else if is_infix(self.token, Builtin::Subtract) {
                Builtin::Subtract
            } else {
                break;
            };
            self.next_token();
            let right = self.term()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn rel_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.sum_suffix(result)?;
        loop {
            let callable = if is_infix(self.token, Builtin::Greater) {
                Builtin::Greater
            } else if is_infix(self.token, Builtin::GreaterEq) {
                Builtin::GreaterEq
            } else if is_infix(self.token, Builtin::Lower) {
                Builtin::Lower
            } else if is_infix(self.token, Builtin::LowerEq) {
                Builtin::LowerEq
            } else {
                break;
            };
            self.next_token();
            let right = self.sum_expr()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn eq_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.rel_suffix(result)?;
        loop {
            let callable = if is_infix(self.token, Builtin::Equal) {
                Builtin::Equal
            } else if is_infix(self.token, Builtin::NotEqual) {
                Builtin::NotEqual
            } else {
                break;
            };
            self.next_token();
            let right = self.rel_expr()?;
            result = Expr::call(callable, vec![result, right], true);
        }
        Ok(result)
    }

    fn and_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.eq_suffix(result)?;
        while is_infix(self.token, Builtin::LogicalAnd) {
            self.next_token();
            let right = self.eq_expr()?;
            result = Expr::call(Builtin::LogicalAnd, vec![result, right], true);
        }
        Ok(result)
    }

    fn expr_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.and_suffix(result)?;
        while is_infix(self.token, Builtin::LogicalOr) {
            self.next_token();
            let right = self.and_expr()?;
            result = Expr::call(Builtin::LogicalOr, vec![result, right], true);
        }
        Ok(result)
    }

    fn list_suffix(&mut self, mut result: Expr<'b>) -> Result<Expr<'b>, Error> {
        result = self.expr_suffix(result)?;
        while matches!(self.token, Token::Sep) {
            self.next_token();
            let right = self.expr()?;
            result = Expr::call(Builtin::Comma, vec![result, right], true);
        }
        Ok(result)
    }
}

fn fold_right<'a>(mut operands: Vec<(Expr<'a>, Option<Builtin<'a>>)>) -> Expr<'a> {
    let (base, unary) = operands.pop().expect("at least one operand");
    let mut result = base;
    if let Some(unary) = unary {
        result = Expr::call(unary, vec![result], true);
    }
    while let Some((base, unary)) = operands.pop() {
        result = Expr::call(Builtin::Pow, vec![base, result], true);
        if let Some(unary) = unary {
            result = Expr::call(unary, vec![result], true);
        }
    }
    result
}

fn take_unary<'a>(mut expression: Expr<'a>, applied: bool) -> (Expr<'a>, Option<Builtin<'a>>) {
    if !applied {
        return (expression, None);
    }
    match &mut expression {
        Expr::Call {
            callable,
            args,
            pure: true,
        } if args.len() == 1 => (args.remove(0), Some(*callable)),
        _ => (expression, None),
    }
}

fn is_infix(token: Token<'_>, expected: Builtin<'static>) -> bool {
    match token {
        Token::Infix(actual) => {
            std::mem::discriminant(&actual) == std::mem::discriminant(&expected)
        }
        _ => false,
    }
}

pub fn compile<'a>(expression: &str, variables: &'a [Variable<'a>]) -> Result<Expr<'a>, Error> {
    compile_with_options(expression, variables, CompileOptions::default())
}

pub fn compile_bytes<'a>(
    expression: &[u8],
    variables: &'a [Variable<'a>],
) -> Result<Expr<'a>, Error> {
    compile_bytes_with_options(expression, variables, CompileOptions::default())
}

pub fn compile_bytes_with_options<'a>(
    expression: &[u8],
    variables: &'a [Variable<'a>],
    options: CompileOptions,
) -> Result<Expr<'a>, Error> {
    let end = expression
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(expression.len());
    let mut state = State::new(&expression[..end], variables, options);
    state.next_token();
    let mut root = state.list()?;
    if !matches!(state.token, Token::End) {
        return Err(state.error());
    }
    root.optimize();
    Ok(root)
}

pub fn compile_with_options<'a>(
    expression: &str,
    variables: &'a [Variable<'a>],
    options: CompileOptions,
) -> Result<Expr<'a>, Error> {
    compile_bytes_with_options(expression.as_bytes(), variables, options)
}

pub fn interp(expression: &str) -> Result<f64, Error> {
    compile(expression, &[]).map(|expression| expression.eval())
}
