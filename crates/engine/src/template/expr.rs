//! The formulas of a garment template (v2 ticket 01): a small arithmetic language, parsed once
//! into an [`Expr`] and evaluated with the values of the names it uses.
//!
//! Syntax (see the README, "Garment templates"):
//!
//! - numbers: `12`, `0.5` (a decimal point, never a comma);
//! - names: `bust`, `chestWidth`, `S.x` (a coordinate of a point), `front.armhole` (the length of
//!   an edge of a piece): letters, digits and `_`, parts joined by `.`, not starting with a digit;
//! - `+ - * /`, a unary `-`, and parentheses, with the usual precedence (`*` and `/` before `+`
//!   and `-`, left to right);
//! - functions: `min(a, b, …)`, `max(a, b, …)`, `abs(x)`, `sqrt(x)`, `hypot(dx, dy)`,
//!   `angle(dx, dy)` (the direction of a vector in degrees: 0 is +x, 90 is +y, down on the
//!   pattern), `sin(degrees)`, `cos(degrees)`, `clamp(x, low, high)`.
//!
//! Every value is a number in centimetres or degrees. Division by zero, the square root of a
//! negative number and a result that is not finite are errors that say where.

use std::fmt;

/// A parsed formula.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    Name(String),
    Neg(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(Function, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

/// The functions of the formula language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    Min,
    Max,
    Abs,
    Sqrt,
    Hypot,
    Angle,
    Sin,
    Cos,
    Clamp,
}

impl Function {
    const ALL: [Function; 9] = [
        Function::Min,
        Function::Max,
        Function::Abs,
        Function::Sqrt,
        Function::Hypot,
        Function::Angle,
        Function::Sin,
        Function::Cos,
        Function::Clamp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Function::Min => "min",
            Function::Max => "max",
            Function::Abs => "abs",
            Function::Sqrt => "sqrt",
            Function::Hypot => "hypot",
            Function::Angle => "angle",
            Function::Sin => "sin",
            Function::Cos => "cos",
            Function::Clamp => "clamp",
        }
    }

    /// The smallest and largest number of arguments (`None`: no largest).
    fn arguments(self) -> (usize, Option<usize>) {
        match self {
            Function::Min | Function::Max => (2, None),
            Function::Abs | Function::Sqrt | Function::Sin | Function::Cos => (1, Some(1)),
            Function::Hypot | Function::Angle => (2, Some(2)),
            Function::Clamp => (3, Some(3)),
        }
    }
}

/// A formula that does not parse: where (a character position from 1) and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    pub column: usize,
    pub message: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "syntax error at character {}: {}",
            self.column, self.message
        )
    }
}

/// Why a formula has no value.
#[derive(Debug, Clone, PartialEq)]
pub enum MathError {
    DivisionByZero,
    SquareRootOfNegative(f64),
    NotFinite,
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MathError::DivisionByZero => write!(f, "division by zero"),
            MathError::SquareRootOfNegative(value) => {
                write!(f, "the square root of a negative number ({value:.4})")
            }
            MathError::NotFinite => write!(f, "the result is not a finite number"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
    Comma,
}

impl Token {
    fn describe(&self) -> String {
        match self {
            Token::Number(n) => format!("the number {n}"),
            Token::Name(name) => format!("the name '{name}'"),
            Token::Plus => "'+'".into(),
            Token::Minus => "'-'".into(),
            Token::Star => "'*'".into(),
            Token::Slash => "'/'".into(),
            Token::Open => "'('".into(),
            Token::Close => "')'".into(),
            Token::Comma => "','".into(),
        }
    }
}

/// The tokens of `text` with their character positions (from 1).
fn tokens(text: &str) -> Result<Vec<(usize, Token)>, SyntaxError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let column = i + 1;
        let single = match c {
            '+' => Some(Token::Plus),
            '-' => Some(Token::Minus),
            '*' => Some(Token::Star),
            '/' => Some(Token::Slash),
            '(' => Some(Token::Open),
            ')' => Some(Token::Close),
            ',' => Some(Token::Comma),
            _ => None,
        };
        if let Some(token) = single {
            out.push((column, token));
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let number: String = chars[start..i].iter().collect();
            let value = number.parse::<f64>().map_err(|_| SyntaxError {
                column,
                message: format!("'{number}' is not a number"),
            })?;
            out.push((column, Token::Number(value)));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
            {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            let parts_ok = name.split('.').all(|part| {
                part.chars()
                    .next()
                    .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            });
            if !parts_ok {
                return Err(SyntaxError {
                    column,
                    message: format!(
                        "'{name}' is not a name (each part after a '.' starts with a letter)"
                    ),
                });
            }
            out.push((column, Token::Name(name)));
        } else {
            return Err(SyntaxError {
                column,
                message: format!("the character '{c}' is not allowed"),
            });
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<(usize, Token)>,
    at: usize,
    /// The position after the last character (for an error at the end).
    end: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(_, t)| t)
    }

    fn column(&self) -> usize {
        self.tokens.get(self.at).map_or(self.end, |(c, _)| *c)
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, SyntaxError> {
        Err(SyntaxError {
            column: self.column(),
            message: message.into(),
        })
    }

    fn found(&self) -> String {
        self.peek()
            .map_or_else(|| "the end of the formula".to_owned(), Token::describe)
    }

    fn sum(&mut self) -> Result<Expr, SyntaxError> {
        let mut left = self.product()?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => Op::Add,
                Some(Token::Minus) => Op::Sub,
                _ => return Ok(left),
            };
            self.at += 1;
            let right = self.product()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn product(&mut self) -> Result<Expr, SyntaxError> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => Op::Mul,
                Some(Token::Slash) => Op::Div,
                _ => return Ok(left),
            };
            self.at += 1;
            let right = self.unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn unary(&mut self) -> Result<Expr, SyntaxError> {
        if self.peek() == Some(&Token::Minus) {
            self.at += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Expr, SyntaxError> {
        match self.peek().cloned() {
            Some(Token::Number(n)) => {
                self.at += 1;
                Ok(Expr::Number(n))
            }
            Some(Token::Open) => {
                self.at += 1;
                let inner = self.sum()?;
                if self.peek() != Some(&Token::Close) {
                    return self.error(format!("expected ')', found {}", self.found()));
                }
                self.at += 1;
                Ok(inner)
            }
            Some(Token::Name(name)) => {
                let column = self.column();
                self.at += 1;
                if self.peek() != Some(&Token::Open) {
                    return Ok(Expr::Name(name));
                }
                let Some(function) = Function::ALL.into_iter().find(|f| f.name() == name) else {
                    let names: Vec<&str> = Function::ALL.iter().map(|f| f.name()).collect();
                    return Err(SyntaxError {
                        column,
                        message: format!(
                            "'{name}' is not a function (the functions are {})",
                            names.join(", ")
                        ),
                    });
                };
                self.at += 1;
                let mut arguments = vec![self.sum()?];
                while self.peek() == Some(&Token::Comma) {
                    self.at += 1;
                    arguments.push(self.sum()?);
                }
                if self.peek() != Some(&Token::Close) {
                    return self.error(format!("expected ',' or ')', found {}", self.found()));
                }
                self.at += 1;
                let (min, max) = function.arguments();
                let count = arguments.len();
                if count < min || max.is_some_and(|max| count > max) {
                    let wanted = match max {
                        Some(max) if max == min => format!("{min}"),
                        Some(max) => format!("{min} to {max}"),
                        None => format!("{min} or more"),
                    };
                    return Err(SyntaxError {
                        column,
                        message: format!("'{name}' takes {wanted} arguments, not {count}"),
                    });
                }
                Ok(Expr::Call(function, arguments))
            }
            _ => self.error(format!(
                "expected a number, a name or '(', found {}",
                self.found()
            )),
        }
    }
}

impl Expr {
    /// Parses a formula.
    pub fn parse(text: &str) -> Result<Expr, SyntaxError> {
        let tokens = tokens(text)?;
        let mut parser = Parser {
            tokens,
            at: 0,
            end: text.chars().count() + 1,
        };
        if parser.peek().is_none() {
            return parser.error("the formula is empty");
        }
        let expr = parser.sum()?;
        if parser.peek().is_some() {
            return parser.error(format!("expected an operator, found {}", parser.found()));
        }
        Ok(expr)
    }

    /// The names that the formula uses, in the order they appear (with repeats).
    pub fn names(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Expr::Number(_) => {}
            Expr::Name(name) => out.push(name),
            Expr::Neg(inner) => inner.collect(out),
            Expr::Binary(_, a, b) => {
                a.collect(out);
                b.collect(out);
            }
            Expr::Call(_, arguments) => arguments.iter().for_each(|a| a.collect(out)),
        }
    }

    /// The value of the formula, with `name` giving the value of each name it uses. An error of
    /// `name` comes back as it is.
    pub fn eval<E>(
        &self,
        name: &mut dyn FnMut(&str) -> Result<f64, E>,
    ) -> Result<f64, EvalError<E>> {
        let value = match self {
            Expr::Number(n) => *n,
            Expr::Name(n) => name(n).map_err(EvalError::Name)?,
            Expr::Neg(inner) => -inner.eval(name)?,
            Expr::Binary(op, a, b) => {
                let (a, b) = (a.eval(name)?, b.eval(name)?);
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div if b == 0.0 => return Err(EvalError::Math(MathError::DivisionByZero)),
                    Op::Div => a / b,
                }
            }
            Expr::Call(function, arguments) => {
                let values = arguments
                    .iter()
                    .map(|a| a.eval(name))
                    .collect::<Result<Vec<f64>, _>>()?;
                match function {
                    Function::Min => values.iter().copied().fold(f64::INFINITY, f64::min),
                    Function::Max => values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    Function::Abs => values[0].abs(),
                    Function::Sqrt if values[0] < 0.0 => {
                        return Err(EvalError::Math(MathError::SquareRootOfNegative(values[0])));
                    }
                    Function::Sqrt => values[0].sqrt(),
                    Function::Hypot => values[0].hypot(values[1]),
                    Function::Angle => values[1].atan2(values[0]).to_degrees(),
                    Function::Sin => values[0].to_radians().sin(),
                    Function::Cos => values[0].to_radians().cos(),
                    Function::Clamp => values[0].max(values[1]).min(values[2]),
                }
            }
        };
        if value.is_finite() {
            Ok(value)
        } else {
            Err(EvalError::Math(MathError::NotFinite))
        }
    }
}

/// Why a formula has no value: a name has none (`E`, from the caller) or the math failed.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalError<E> {
    Name(E),
    Math(MathError),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> f64 {
        Expr::parse(text)
            .unwrap()
            .eval(&mut |name: &str| match name {
                "bust" => Ok(88.0),
                "S.x" => Ok(18.0),
                _ => Err(name.to_owned()),
            })
            .unwrap()
    }

    #[test]
    fn formulas_follow_the_usual_precedence() {
        assert_eq!(value("bust / 4 + 2"), 24.0);
        assert_eq!(value("2 + bust / 4"), 24.0);
        assert_eq!(value("(2 + bust) / 4"), 22.5);
        assert_eq!(value("10 - 4 - 3"), 3.0);
        assert_eq!(value("-S.x + 20"), 2.0);
        assert_eq!(value("- -3"), 3.0);
        assert_eq!(value("bust * 2 / 10 + 0.5"), 18.1);
        assert_eq!(value("min(3, 1, 2) + max(4, 5)"), 6.0);
        assert_eq!(value("sqrt(25) + abs(-1) + hypot(3, 4)"), 11.0);
        assert!((value("angle(1, 1)") - 45.0).abs() < 1e-12);
        assert!((value("angle(0, 1)") - 90.0).abs() < 1e-12);
        assert!((value("cos(60) + sin(30)") - 1.0).abs() < 1e-12);
        assert_eq!(value("clamp(bust, 0, 50)"), 50.0);
        assert_eq!(
            Expr::parse("hypot(S.x - N.x, S.y)").unwrap().names(),
            ["S.x", "N.x", "S.y"]
        );
    }

    #[test]
    fn a_syntax_error_says_where_and_what() {
        for (text, column, message) in [
            (
                "bust / ",
                8,
                "expected a number, a name or '(', found the end of the formula",
            ),
            (
                "bust + * 2",
                8,
                "expected a number, a name or '(', found '*'",
            ),
            (
                "(bust + 2",
                10,
                "expected ')', found the end of the formula",
            ),
            ("bust 2", 6, "expected an operator, found the number 2"),
            ("", 1, "the formula is empty"),
            ("bust % 2", 6, "the character '%' is not allowed"),
            ("1.2.3", 1, "'1.2.3' is not a number"),
            (
                "S.2x",
                1,
                "'S.2x' is not a name (each part after a '.' starts with a letter)",
            ),
            (
                "sqr(4)",
                1,
                "'sqr' is not a function (the functions are min, max, abs, sqrt, hypot, angle, sin, cos, clamp)",
            ),
            ("min(4)", 1, "'min' takes 2 or more arguments, not 1"),
            ("hypot(1, 2, 3)", 1, "'hypot' takes 2 arguments, not 3"),
            (
                "max(1, 2",
                9,
                "expected ',' or ')', found the end of the formula",
            ),
        ] {
            assert_eq!(
                Expr::parse(text),
                Err(SyntaxError {
                    column,
                    message: message.into()
                }),
                "{text}"
            );
        }
        let error = Expr::parse("bust +").unwrap_err();
        assert_eq!(
            error.to_string(),
            "syntax error at character 7: expected a number, a name or '(', found the end of the formula"
        );
    }

    #[test]
    fn math_errors_and_unknown_names_come_back() {
        let eval = |text: &str| {
            Expr::parse(text)
                .unwrap()
                .eval(&mut |name: &str| Err::<f64, String>(name.to_owned()))
        };
        assert_eq!(
            eval("1 / (2 - 2)"),
            Err(EvalError::Math(MathError::DivisionByZero))
        );
        assert_eq!(
            eval("sqrt(1 - 5)"),
            Err(EvalError::Math(MathError::SquareRootOfNegative(-4.0)))
        );
        assert_eq!(eval("1 + chest"), Err(EvalError::Name("chest".into())));
    }
}
