use hayro_syntax::content;
use hayro_syntax::object::Number;
use hayro_syntax::object::Stream;
use hayro_syntax::reader::Reader;
use hayro_syntax::reader::{ReaderContext, ReaderExt};
use std::array;
use std::sync::OnceLock;

mod batch;
use batch::Program;

#[derive(Debug)]
pub(crate) struct Type4 {
    program: Vec<PostScriptOp>,
    // Most uses (e.g. transfer functions) supply one sample at a time.
    // Only lower when a caller actually has a span to sample.
    compiled: OnceLock<Option<Program>>,
}

impl Type4 {
    pub(crate) fn new(stream: &Stream<'_>) -> Option<Self> {
        Some(Self::from_ops(parse_procedure(
            &stream.decoded_data().ok()?,
        )?))
    }

    fn from_ops(program: Vec<PostScriptOp>) -> Self {
        Self {
            program,
            compiled: OnceLock::new(),
        }
    }

    pub(super) fn eval_span(
        &self,
        input: &[f32],
        output: &mut [f32],
        domain: &[super::Interval],
        range: &[super::Interval],
    ) -> Option<()> {
        self.compiled
            .get_or_init(|| Program::lower(&self.program, domain, range.len()))
            .as_ref()?
            .eval(input, output, domain, range)
    }

    /// Evaluate the function with the given input.
    pub(crate) fn eval(&self, input: &[f32], output: &mut [f32]) -> Option<()> {
        let stack = self.run(input)?;
        let items = stack.items();
        let values = &items[items.len().checked_sub(output.len())?..];

        for (output, value) in output.iter_mut().zip(values) {
            *output = value.as_f32();
        }

        Some(())
    }

    fn run(&self, input: &[f32]) -> Option<InterpreterStack> {
        let mut stack = InterpreterStack::new();

        for input in input {
            stack.push(Argument::Float(*input))?;
        }

        eval_inner(&self.program, &mut stack)?;

        Some(stack)
    }
}

#[derive(Clone, Copy)]
enum Argument {
    Float(f32),
    Bool(bool),
}

impl Default for Argument {
    fn default() -> Self {
        Self::Float(0.0)
    }
}

impl Argument {
    fn as_bool(&self) -> bool {
        match self {
            Self::Float(f) => *f != 0.0,
            Self::Bool(b) => *b,
        }
    }

    fn as_f32(&self) -> f32 {
        match self {
            Self::Float(f) => *f,
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Clone)]
struct ArgumentsStack<T: Default, const C: usize> {
    stack: [T; C],
    len: usize,
}

impl<T: Default, const C: usize> ArgumentsStack<T, C> {
    fn new() -> Self {
        Self {
            stack: array::from_fn(|_| T::default()),
            len: 0,
        }
    }

    #[inline]
    fn len(&self) -> usize {
        self.len
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    fn push(&mut self, n: T) -> Option<()> {
        if self.len == C {
            None
        } else {
            self.stack[self.len] = n;
            self.len += 1;

            Some(())
        }
    }

    #[inline]
    fn at(&self, index: usize) -> Option<&T> {
        if index >= self.len {
            None
        } else {
            Some(&self.stack[index])
        }
    }

    #[inline]
    fn last(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            Some(&self.stack[self.len - 1])
        }
    }

    #[inline]
    fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            None
        } else {
            self.len -= 1;
            Some(std::mem::take(&mut self.stack[self.len]))
        }
    }

    #[inline]
    fn items(&self) -> &[T] {
        &self.stack[..self.len]
    }

    #[inline]
    fn items_mut(&mut self) -> &mut [T] {
        &mut self.stack[..self.len]
    }
}

const STACK_SIZE: usize = 100;
type InterpreterStack = ArgumentsStack<Argument, STACK_SIZE>;
type ParseStack = ArgumentsStack<Vec<PostScriptOp>, 2>;

// Both machines use the same shuffles. Only the scalar machine can resolve
// a sample-dependent count, index or rotation.
fn shuffle<T: Copy + Default>(
    op: &PostScriptOp,
    stack: &mut ArgumentsStack<T, STACK_SIZE>,
    value: impl Fn(T) -> Option<f32>,
) -> Option<()> {
    match op {
        PostScriptOp::Copy => {
            let n = value(stack.pop()?)? as u32 as usize;
            let start = stack.len().checked_sub(n)?;
            for i in start..stack.len() {
                stack.push(*stack.at(i)?)?;
            }
        }
        PostScriptOp::Dup => stack.push(*stack.last()?)?,
        PostScriptOp::Exch => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push(b)?;
            stack.push(a)?;
        }
        PostScriptOp::Index => {
            let n = value(stack.pop()?)? as u32 as usize;
            let index = stack.len().checked_sub(n)?.checked_sub(1)?;
            stack.push(*stack.at(index)?)?;
        }
        PostScriptOp::Pop => {
            stack.pop()?;
        }
        PostScriptOp::Roll => {
            let j = value(stack.pop()?)? as i32;
            let n = value(stack.pop()?)? as u32 as usize;
            let start = stack.len().checked_sub(n)?;
            if n != 0 {
                stack.items_mut()[start..].rotate_right(j.rem_euclid(n as i32) as usize);
            }
        }
        _ => return None,
    }
    Some(())
}

fn eval_inner(procedure: &[PostScriptOp], stack: &mut InterpreterStack) -> Option<()> {
    for op in procedure {
        let result = match op {
            PostScriptOp::Number(n) => Argument::Float(n.as_f64() as f32),
            PostScriptOp::True => Argument::Bool(true),
            PostScriptOp::False => Argument::Bool(false),
            PostScriptOp::Math(op) => {
                let b = stack.pop()?;
                let a = if op.unary() { b } else { stack.pop()? };
                let op = op.typed(matches!(a, Argument::Bool(_)) || matches!(b, Argument::Bool(_)));
                let [value] = op.apply(&[a.as_f32()], &[b.as_f32()])?;
                if op.boolean() {
                    Argument::Bool(value != 0.0)
                } else {
                    Argument::Float(value)
                }
            }
            PostScriptOp::If(branches) => {
                let branch = if stack.pop()?.as_bool() {
                    &branches.0
                } else {
                    &branches.1
                };
                eval_inner(branch, stack)?;
                continue;
            }
            _ => {
                shuffle(op, stack, |v| Some(v.as_f32()))?;
                continue;
            }
        };
        stack.push(result)?;
    }
    Some(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Math {
    Abs,
    Atan,
    Add,
    Ceiling,
    Cos,
    Cvi,
    Cvr,
    Div,
    Exp,
    Floor,
    Idiv,
    Ln,
    Log,
    Mod,
    Mul,
    Neg,
    Round,
    Sin,
    Sqrt,
    Sub,
    Truncate,
    And,
    Bitshift,
    Eq,
    Ge,
    Gt,
    Le,
    Lt,
    Ne,
    Not,
    Or,
    Xor,
    BoolAnd,
    BoolNot,
    BoolOr,
    BoolXor,
}

impl Math {
    fn unary(self) -> bool {
        use Math::*;
        matches!(
            self,
            Abs | Ceiling
                | Cos
                | Cvi
                | Cvr
                | Floor
                | Ln
                | Log
                | Neg
                | Round
                | Sin
                | Sqrt
                | Truncate
                | Not
                | BoolNot
        )
    }

    fn typed(self, logical: bool) -> Self {
        if !logical {
            return self;
        }
        match self {
            Self::And => Self::BoolAnd,
            Self::Not => Self::BoolNot,
            Self::Or => Self::BoolOr,
            Self::Xor => Self::BoolXor,
            op => op,
        }
    }

    fn boolean(self) -> bool {
        use Math::*;
        matches!(
            self,
            Eq | Ge | Gt | Le | Lt | Ne | BoolAnd | BoolNot | BoolOr | BoolXor
        )
    }

    // Dispatch once for all lanes. The interpreter uses the same kernels with N = 1.
    #[inline]
    fn apply<const N: usize>(self, a: &[f32; N], b: &[f32; N]) -> Option<[f32; N]> {
        use Math::*;
        macro_rules! lanes {
            ($i:ident, $expr:expr) => {
                array::from_fn(|$i| $expr)
            };
        }
        Some(match self {
            Abs => lanes!(i, b[i].abs()),
            Add => lanes!(i, a[i] + b[i]),
            Atan => lanes!(i, {
                let angle = a[i].atan2(b[i]).to_degrees() % 360.0;
                if angle < 0.0 { angle + 360.0 } else { angle }
            }),
            Ceiling => lanes!(i, b[i].ceil()),
            Cos => lanes!(i, b[i].to_radians().cos()),
            Cvi | Truncate => lanes!(i, b[i].trunc()),
            Cvr => *b,
            Div => lanes!(i, a[i] / b[i]),
            Exp => lanes!(i, a[i].powf(b[i])),
            Floor => lanes!(i, b[i].floor()),
            Idiv => {
                // Zero and MIN / -1 must fail the evaluation, not panic.
                let mut values = [0.0; N];
                for i in 0..N {
                    values[i] = (a[i] as i32).checked_div(b[i] as i32)? as f32;
                }
                values
            }
            Ln => lanes!(i, b[i].ln()),
            Log => lanes!(i, b[i].log10()),
            Mod => remainder(a, b),
            Mul => lanes!(i, a[i] * b[i]),
            Neg => lanes!(i, -b[i]),
            // PostScript breaks half ties towards positive infinity.
            Round => lanes!(
                i,
                if b[i].fract() == -0.5 {
                    b[i].ceil()
                } else {
                    b[i].round()
                }
            ),
            Sin => lanes!(i, b[i].to_radians().sin()),
            Sqrt => lanes!(i, b[i].sqrt()),
            Sub => lanes!(i, a[i] - b[i]),
            And => lanes!(i, (a[i] as i32 & b[i] as i32) as f32),
            Bitshift => lanes!(i, {
                let num = a[i] as u32;
                let shift = b[i] as i32;
                if shift >= 0 {
                    num.wrapping_shl(shift as u32) as f32
                } else {
                    num.wrapping_shr(shift.unsigned_abs()) as f32
                }
            }),
            Eq => lanes!(i, u8::from(a[i] == b[i]) as f32),
            Ge => lanes!(i, u8::from(a[i] >= b[i]) as f32),
            Gt => lanes!(i, u8::from(a[i] > b[i]) as f32),
            Le => lanes!(i, u8::from(a[i] <= b[i]) as f32),
            Lt => lanes!(i, u8::from(a[i] < b[i]) as f32),
            Ne => lanes!(i, u8::from(a[i] != b[i]) as f32),
            Not => lanes!(i, (!(b[i] as i32)) as f32),
            Or => lanes!(i, (a[i] as i32 | b[i] as i32) as f32),
            Xor => lanes!(i, (a[i] as i32 ^ b[i] as i32) as f32),
            BoolAnd => lanes!(i, u8::from(a[i] != 0.0 && b[i] != 0.0) as f32),
            BoolNot => lanes!(i, u8::from(b[i] == 0.0) as f32),
            BoolOr => lanes!(i, u8::from(a[i] != 0.0 || b[i] != 0.0) as f32),
            BoolXor => lanes!(i, u8::from((a[i] != 0.0) ^ (b[i] != 0.0)) as f32),
        })
    }
}

// For a quotient with at most 28 integer bits, division in f64 cannot
// round across an integer: a nonintegral ratio of f32 mantissas near an
// integer is at least 2^-24 away, and the rounding error is < 2^-25.
// The truncated quotient times the divisor fits in 28 + 24 bits, so the
// subtraction is exact too. This avoids a scalar library call per lane.
fn remainder<const N: usize>(a: &[f32; N], b: &[f32; N]) -> [f32; N] {
    if N > 1 {
        let q: [f64; N] = array::from_fn(|i| f64::from(a[i]) / f64::from(b[i]));
        if (0..N).all(|i| q[i].abs() < f64::from(1 << 28) && b[i].is_finite()) {
            return array::from_fn(|i| {
                let product = f64::from(q[i] as i32) * f64::from(b[i]);
                ((f64::from(a[i]) - product) as f32).copysign(a[i])
            });
        }
    }
    array::from_fn(|i| a[i] % b[i])
}

/// The deepest nested `{ ... }` procedure a type 4 function may contain. A legitimate
/// PostScript calculator function never nests anywhere near this.
const MAX_PROCEDURE_DEPTH: usize = 50;

fn parse_procedure(data: &[u8]) -> Option<Vec<PostScriptOp>> {
    let mut r = Reader::new(data);
    parse_procedure_inner(&mut r, 0)
}

fn parse_procedure_inner(r: &mut Reader<'_>, depth: usize) -> Option<Vec<PostScriptOp>> {
    // Nested `{ ... }` procedures recurse, and a function's stream is untrusted: past
    // `MAX_PROCEDURE_DEPTH` the function is refused rather than parsed deeper, so a stream of
    // nested braces cannot overflow the stack (a `catch_unwind` cannot catch that).
    if depth >= MAX_PROCEDURE_DEPTH {
        return None;
    }

    let mut stack = ParseStack::new();

    let mut ops = vec![];
    r.skip_white_spaces_and_comments();
    r.forward_tag(b"{")?;

    loop {
        r.skip_white_spaces_and_comments();

        if r.peek_byte()? == b'}' {
            r.forward_tag(b"}")?;

            break;
        } else if r.peek_byte()? == b'{' {
            stack.push(parse_procedure_inner(r, depth + 1)?);
        } else {
            let op = PostScriptOp::from_reader(r, &mut stack)?;
            ops.push(op);
        }
    }

    Some(ops)
}

#[derive(Debug, Clone, PartialEq)]
enum PostScriptOp {
    Number(Number),
    Math(Math),
    True,
    False,
    If(Box<(Vec<Self>, Vec<Self>)>),
    Copy,
    Dup,
    Exch,
    Index,
    Pop,
    Roll,
}

impl PostScriptOp {
    fn from_reader(r: &mut Reader<'_>, stack: &mut ParseStack) -> Option<Self> {
        let op = if let Some(n) = r.read::<Number>(&ReaderContext::dummy()) {
            // TODO: Support radix numbers
            Self::Number(n)
        } else {
            let op = r.read::<content::Operator<'_>>(&ReaderContext::dummy())?;
            match op.as_ref() {
                b"abs" => Self::Math(Math::Abs),
                b"add" => Self::Math(Math::Add),
                b"atan" => Self::Math(Math::Atan),
                b"ceiling" => Self::Math(Math::Ceiling),
                b"cos" => Self::Math(Math::Cos),
                b"cvi" => Self::Math(Math::Cvi),
                b"cvr" => Self::Math(Math::Cvr),
                b"div" => Self::Math(Math::Div),
                b"exp" => Self::Math(Math::Exp),
                b"floor" => Self::Math(Math::Floor),
                b"idiv" => Self::Math(Math::Idiv),
                b"ln" => Self::Math(Math::Ln),
                b"log" => Self::Math(Math::Log),
                b"mod" => Self::Math(Math::Mod),
                b"mul" => Self::Math(Math::Mul),
                b"neg" => Self::Math(Math::Neg),
                b"round" => Self::Math(Math::Round),
                b"sin" => Self::Math(Math::Sin),
                b"sqrt" => Self::Math(Math::Sqrt),
                b"sub" => Self::Math(Math::Sub),
                b"truncate" => Self::Math(Math::Truncate),
                b"and" => Self::Math(Math::And),
                b"bitshift" => Self::Math(Math::Bitshift),
                b"eq" => Self::Math(Math::Eq),
                b"false" => Self::False,
                b"ge" => Self::Math(Math::Ge),
                b"gt" => Self::Math(Math::Gt),
                b"le" => Self::Math(Math::Le),
                b"lt" => Self::Math(Math::Lt),
                b"ne" => Self::Math(Math::Ne),
                b"not" => Self::Math(Math::Not),
                b"or" => Self::Math(Math::Or),
                b"true" => Self::True,
                b"xor" => Self::Math(Math::Xor),
                b"if" => Self::If(Box::new((stack.pop()?, Vec::new()))),
                b"ifelse" => {
                    let s = stack.pop()?;
                    let f = stack.pop()?;
                    Self::If(Box::new((f, s)))
                }
                b"copy" => Self::Copy,
                b"dup" => Self::Dup,
                b"exch" => Self::Exch,
                b"index" => Self::Index,
                b"pop" => Self::Pop,
                b"roll" => Self::Roll,
                _ => {
                    return None;
                }
            }
        };

        Some(op)
    }
}

#[cfg(test)]
mod tests {
    use crate::function::type4::{PostScriptOp, Type4, parse_procedure};
    use crate::function::{Function, FunctionType, Interval, Repr};
    use std::f32::consts::LN_10;
    use std::sync::Arc;

    use hayro_syntax::object::Number;

    #[test]
    fn lex_1() {
        let program = b"{ copy dup 2.0 exch roll }";
        let parsed = parse_procedure(program).unwrap();

        assert_eq!(
            parsed,
            vec![
                PostScriptOp::Copy,
                PostScriptOp::Dup,
                PostScriptOp::Number(Number::from_f32(2.0)),
                PostScriptOp::Exch,
                PostScriptOp::Roll,
            ]
        );
    }

    #[test]
    fn lex_3() {
        let program = b" {  {dup exch} if {0} {1} ifelse }";
        let parsed = parse_procedure(program).unwrap();

        assert_eq!(
            parsed,
            vec![
                PostScriptOp::If(Box::new((
                    vec![PostScriptOp::Dup, PostScriptOp::Exch],
                    vec![]
                ))),
                PostScriptOp::If(Box::new((
                    vec![PostScriptOp::Number(Number::from_i32(0))],
                    vec![PostScriptOp::Number(Number::from_i32(1))]
                )))
            ]
        );
    }

    fn op_impl(prog: &str, out: &[f32]) {
        let procedure = format!("{{{prog}}}");
        let procedure = parse_procedure(procedure.as_bytes()).unwrap();

        let type4 = Type4::from_ops(procedure);
        let stack = type4.run(&[]).unwrap();
        let res = stack.items().iter().map(|i| i.as_f32()).collect::<Vec<_>>();

        assert_eq!(res.as_slice(), out);
    }

    #[test]
    fn op_abs() {
        op_impl("4.5 abs", &[4.5]);
        op_impl("-3 abs", &[3.0]);
        op_impl("0 abs", &[0.0]);
    }

    #[test]
    fn op_atan() {
        op_impl("0 1 atan", &[0.0]);
        op_impl("1 0 atan", &[90.0]);
        op_impl("-100 0 atan", &[270.0]);
        op_impl("4 4 atan", &[45.0]);
    }

    #[test]
    fn op_ceiling() {
        op_impl("3.2 ceiling", &[4.0]);
        op_impl("-4.8 ceiling", &[-4.0]);
        op_impl("99 ceiling", &[99.0]);
    }

    #[test]
    fn op_cos() {
        op_impl("0 cos", &[1.0]);
        // Should be zero, but floating point impreciseness.
        op_impl("90 cos", &[-4.371139e-8]);
    }

    #[test]
    fn op_cvi() {
        op_impl("-47.8 cvi", &[-47.0]);
        op_impl("520.9 cvi", &[520.0]);
    }

    #[test]
    fn op_cvr() {
        op_impl("-47.8 cvr", &[-47.8]);
        op_impl("520 cvr", &[520.0]);
    }

    #[test]
    fn op_div() {
        op_impl("3 2 div", &[1.5]);
        op_impl("4 2 div", &[2.0]);
    }

    #[test]
    fn op_exp() {
        op_impl("9 0.5 exp", &[3.0]);
        op_impl("-9 -1 exp", &[-0.11111111]);
    }

    #[test]
    fn op_floor() {
        op_impl("3.2 floor", &[3.0]);
        op_impl("-4.8 floor", &[-5.0]);
        op_impl("99 floor", &[99.0]);
    }

    #[test]
    fn op_idiv() {
        op_impl("3 2 idiv", &[1.0]);
        op_impl("4 2 idiv", &[2.0]);
        op_impl("-5 2 idiv", &[-2.0]);
    }

    #[test]
    fn op_ln() {
        op_impl("10 ln", &[LN_10]);
        op_impl("100 ln", &[4.6051702]);
    }

    #[test]
    fn op_log() {
        op_impl("10 log", &[1.0]);
        op_impl("100 log", &[2.0]);
    }

    #[test]
    fn op_mod() {
        op_impl("5 3 mod", &[2.0]);
        op_impl("5 2 mod", &[1.0]);
        op_impl("-5 3 mod", &[-2.0]);
    }

    #[test]
    fn op_mul() {
        op_impl("5 3 mul", &[15.0]);
        op_impl("-2 6 mul", &[-12.0]);
    }

    #[test]
    fn op_neg() {
        op_impl("4.5 neg", &[-4.5]);
        op_impl("-3 neg", &[3.0]);
    }

    #[test]
    fn op_round() {
        op_impl("3.2 round", &[3.0]);
        op_impl("6.5 round", &[7.0]);
        op_impl("-4.8 round", &[-5.0]);
        op_impl("-6.5 round", &[-6.0]);
        op_impl("99 round", &[99.0]);
    }

    #[test]
    fn op_sin() {
        op_impl("0.0 sin", &[0.0]);
        op_impl("90.0 sin", &[1.0]);
    }

    #[test]
    fn op_sqrt() {
        op_impl("100 sqrt", &[10.0]);
    }

    #[test]
    fn op_sub() {
        op_impl("3 4 sub", &[-1.0]);
        op_impl("6 0 sub", &[6.0]);
    }

    #[test]
    fn op_truncate() {
        op_impl("3.2 truncate", &[3.0]);
        op_impl("-4.8 truncate", &[-4.0]);
        op_impl("99 truncate", &[99.0]);
    }

    #[test]
    fn op_and() {
        op_impl("true true and not", &[0.0]);
        op_impl("true true and", &[1.0]);
        op_impl("true false and", &[0.0]);
        op_impl("false true and", &[0.0]);
        op_impl("false false and", &[0.0]);
        op_impl("99 1 and", &[1.0]);
        op_impl("52 7 and", &[4.0]);
    }

    #[test]
    fn op_bitshift() {
        op_impl("7 3 bitshift", &[56.0]);
        op_impl("142 -3 bitshift", &[17.0]);
    }

    #[test]
    fn op_eq() {
        op_impl("4 4 eq not", &[0.0]);
        op_impl("4.0 4 eq", &[1.0]);
        op_impl("-2.0 -3 eq", &[0.0]);
    }

    #[test]
    fn op_false() {
        op_impl("false", &[0.0]);
    }

    #[test]
    fn op_ge() {
        op_impl("4.2 4 ge", &[1.0]);
        op_impl("4.2 4.2 ge", &[1.0]);
        op_impl("4.2 6 ge", &[0.0]);
    }

    #[test]
    fn op_gt() {
        op_impl("4.2 4 gt", &[1.0]);
        op_impl("4.2 4.2 gt", &[0.0]);
        op_impl("4.2 6 gt", &[0.0]);
    }

    #[test]
    fn op_le() {
        op_impl("4.2 4 le", &[0.0]);
        op_impl("4.2 4.2 le", &[1.0]);
        op_impl("4.2 6 le", &[1.0]);
    }

    #[test]
    fn op_lt() {
        op_impl("4.2 4 lt", &[0.0]);
        op_impl("4.2 4.2 lt", &[0.0]);
        op_impl("4.2 6 lt", &[1.0]);
    }

    #[test]
    fn op_ne() {
        op_impl("3.0 3 ne", &[0.0]);
        op_impl("3.0 3.0 ne", &[0.0]);
        op_impl("3.0 3.1 ne", &[1.0]);
    }

    #[test]
    fn op_not() {
        op_impl("true not", &[0.0]);
        op_impl("false not", &[1.0]);
        op_impl("52 not", &[-53.0]);
    }

    #[test]
    fn op_or() {
        op_impl("true true or", &[1.0]);
        op_impl("true false or", &[1.0]);
        op_impl("false true or", &[1.0]);
        op_impl("false false or", &[0.0]);
        op_impl("17 5 or", &[21.0]);
    }

    #[test]
    fn op_xor() {
        op_impl("true true xor", &[0.0]);
        op_impl("true false xor", &[1.0]);
        op_impl("false true xor", &[1.0]);
        op_impl("false false xor", &[0.0]);
        op_impl("7 3 xor", &[4.0]);
        op_impl("12 3 xor", &[15.0]);
    }

    #[test]
    fn op_if() {
        op_impl("true { 1.0 } if", &[1.0]);
        op_impl("false { 1.0 } if", &[]);
    }

    #[test]
    fn op_ifelse() {
        op_impl("true { 1.0 } { 2.0 } ifelse", &[1.0]);
        op_impl("false { 1.0 } { 2.0 } ifelse", &[2.0]);
    }

    #[test]
    fn op_copy() {
        op_impl("1 2 3 2 copy", &[1.0, 2.0, 3.0, 2.0, 3.0]);
        op_impl("1 2 3 0 copy", &[1.0, 2.0, 3.0]);
    }

    #[test]
    fn op_dup() {
        op_impl("1 2 3 dup", &[1.0, 2.0, 3.0, 3.0]);
    }

    #[test]
    fn op_exch() {
        op_impl("1 2 3 exch", &[1.0, 3.0, 2.0]);
    }

    #[test]
    fn op_index() {
        op_impl("1 2 3 4 0 index", &[1.0, 2.0, 3.0, 4.0, 4.0]);
        op_impl("1 2 3 4 3 index", &[1.0, 2.0, 3.0, 4.0, 1.0]);
    }

    #[test]
    fn op_pop() {
        op_impl("1 2 3 pop", &[1.0, 2.0]);
    }

    #[test]
    fn op_roll() {
        op_impl("1 2 3 3 -1 roll", &[2.0, 3.0, 1.0]);
        op_impl("1 2 3 3 1 roll", &[3.0, 1.0, 2.0]);
        op_impl("1 2 3 3 0 roll", &[1.0, 2.0, 3.0]);
        op_impl("1 2 3 3 5 roll", &[2.0, 3.0, 1.0]);
        op_impl("0 2 roll", &[]);
        op_impl(
            "1 2 3 4 5 6 7 5 2 roll",
            &[1.0, 2.0, 6.0, 7.0, 3.0, 4.0, 5.0],
        );
    }

    #[test]
    fn domain() {
        let procedure = parse_procedure(b"{  }").unwrap();

        let type4 = Function(Arc::new(Repr {
            domain: vec![
                Interval {
                    min: -5.0,
                    max: 5.0
                };
                3
            ],
            range: None,
            num_outputs: 3,
            function_type: FunctionType::Type4(Type4::from_ops(procedure)),
        }));

        let res = type4.eval_one(&[-10.0, -2.0, 6.0]).unwrap();

        assert_eq!(res.as_slice(), &[-5.0, -2.0, 5.0]);
    }
}
