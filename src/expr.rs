use crate::Builtin;
use std::cell::Cell;
use std::fmt;

#[derive(Clone, Copy)]
pub enum Binding<'a> {
    Variable(&'a Cell<f64>),
    Function {
        arity: u8,
        pure: bool,
        callback: &'a dyn Fn(&[f64]) -> f64,
    },
}

#[derive(Clone, Copy)]
pub struct Variable<'a> {
    pub name: &'a str,
    pub binding: Binding<'a>,
}

impl<'a> Variable<'a> {
    pub const fn new(name: &'a str, value: &'a Cell<f64>) -> Self {
        Self {
            name,
            binding: Binding::Variable(value),
        }
    }
    pub const fn function(
        name: &'a str,
        arity: u8,
        pure: bool,
        callback: &'a dyn Fn(&[f64]) -> f64,
    ) -> Self {
        Self {
            name,
            binding: Binding::Function {
                arity,
                pure,
                callback,
            },
        }
    }
}

impl fmt::Debug for Variable<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.binding {
            Binding::Variable(_) => formatter.debug_tuple("Variable").field(&self.name).finish(),
            Binding::Function { arity, pure, .. } => formatter
                .debug_struct("Function")
                .field("name", &self.name)
                .field("arity", &arity)
                .field("pure", &pure)
                .finish(),
        }
    }
}

#[derive(Clone)]
pub enum Expr<'a> {
    Constant(f64),
    Variable(&'a Cell<f64>),
    Call {
        callable: Builtin<'a>,
        args: Vec<Expr<'a>>,
        pure: bool,
    },
}

impl fmt::Debug for Expr<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Constant(value) => formatter.debug_tuple("Constant").field(value).finish(),
            Self::Variable(_) => formatter.write_str("Variable(<cell>)"),
            Self::Call {
                callable,
                args,
                pure,
            } => formatter
                .debug_struct("Call")
                .field("callable", callable)
                .field("args", args)
                .field("pure", pure)
                .finish(),
        }
    }
}

impl Drop for Expr<'_> {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        if let Self::Call { args, .. } = self {
            pending.append(args);
        }
        while let Some(mut expression) = pending.pop() {
            if let Self::Call { args, .. } = &mut expression {
                pending.append(args);
            }
        }
    }
}

impl<'a> Expr<'a> {
    pub(crate) fn call(callable: Builtin<'a>, args: Vec<Self>, pure: bool) -> Self {
        Self::Call {
            callable,
            args,
            pure,
        }
    }

    pub fn eval(&self) -> f64 {
        enum Work<'a, 'b> {
            Node(&'a Expr<'b>),
            Apply(&'a Builtin<'b>, usize),
        }
        let mut work = vec![Work::Node(self)];
        let mut values = Vec::new();
        while let Some(next) = work.pop() {
            match next {
                Work::Node(Expr::Constant(value)) => values.push(*value),
                Work::Node(Expr::Variable(value)) => values.push(value.get()),
                Work::Node(Expr::Call { callable, args, .. }) => {
                    work.push(Work::Apply(callable, args.len()));
                    for argument in args.iter().rev() {
                        work.push(Work::Node(argument));
                    }
                }
                Work::Apply(callable, arity) => {
                    let arguments = values.split_off(values.len() - arity);
                    values.push(callable.apply(&arguments));
                }
            }
        }
        values.pop().unwrap_or(f64::NAN)
    }

    pub(crate) fn optimize(&mut self) {
        enum Work<'a> {
            Node(Expr<'a>),
            Assemble(Builtin<'a>, usize, bool),
        }
        let root = std::mem::replace(self, Self::Constant(f64::NAN));
        let mut work = vec![Work::Node(root)];
        let mut results = Vec::new();
        while let Some(next) = work.pop() {
            match next {
                Work::Node(mut expression) => match &mut expression {
                    Self::Constant(_) | Self::Variable(_) | Self::Call { pure: false, .. } => {
                        results.push(expression);
                    }
                    Self::Call {
                        callable,
                        args,
                        pure,
                    } => {
                        let callable = *callable;
                        let pure = *pure;
                        let args = std::mem::take(args);
                        work.push(Work::Assemble(callable, args.len(), pure));
                        for argument in args.into_iter().rev() {
                            work.push(Work::Node(argument));
                        }
                    }
                },
                Work::Assemble(callable, arity, pure) => {
                    let args = results.split_off(results.len() - arity);
                    if args.iter().all(Self::is_constant) {
                        let value = Self::call(callable, args, pure).eval();
                        results.push(Self::Constant(value));
                    } else {
                        results.push(Self::call(callable, args, pure));
                    }
                }
            }
        }
        *self = results.pop().unwrap_or(Self::Constant(f64::NAN));
    }

    pub fn is_constant(&self) -> bool {
        matches!(self, Self::Constant(_))
    }
}
