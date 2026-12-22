use hayro_syntax::content;
use hayro_syntax::object::Number;
use hayro_syntax::object::Stream;
use hayro_syntax::reader::Reader;
use hayro_syntax::reader::{ReaderContext, ReaderExt};
use std::array;
use std::sync::OnceLock;

mod batch;
#[derive(Debug)]
enum Program {
    Regions(regions::Plan),
    Batch(batch::Program),
}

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
        match self
            .compiled
            .get_or_init(|| {
                regions::Plan::lower(&self.program, domain, range.len())
                    .map(Program::Regions)
                    .or_else(|| {
                        batch::Program::lower(&self.program, domain, range.len())
                            .map(Program::Batch)
                    })
            })
            .as_ref()?
        {
            Program::Regions(plan) => plan.eval(input, output, domain, range),
            Program::Batch(plan) => plan.eval(input, output, domain, range),
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

// Numeric straight-line regions between stack joins. Interning expressions
// drops shuffles and common subexpressions before comparing adjacent regions:
// two ways of spelling the same stack manipulation make the same loop body.
// The ordinary batch compiler handles dynamic shapes, nested conditionals,
// boolean stack values and operations that can fail (even if their result dies).
mod regions {
    use super::{ArgumentsStack, Math, PostScriptOp as Op, STACK_SIZE, shuffle};
    use crate::function::Interval;
    use rustc_hash::FxHashMap;
    use std::array;

    type Reg = u16;
    type Stack = ArgumentsStack<Reg, STACK_SIZE>;
    const LANES: usize = 16;
    type Values = [f32; LANES];

    #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
    enum Expr {
        Input(Reg),
        Literal(u32),
        Apply(Math, Reg, Reg),
        Select(Reg, Reg, Reg),
    }

    #[derive(Default)]
    struct Builder {
        nodes: Vec<Expr>,
        ids: FxHashMap<Expr, Reg>,
    }

    impl Builder {
        fn intern(&mut self, e: Expr) -> Option<Reg> {
            if let Some(&r) = self.ids.get(&e) {
                return Some(r);
            }
            let r = Reg::try_from(self.nodes.len()).ok()?;
            self.nodes.push(e);
            self.ids.insert(e, r);
            Some(r)
        }

        fn literal(&self, r: Reg) -> Option<f32> {
            match self.nodes[r as usize] {
                Expr::Literal(bits) => Some(f32::from_bits(bits)),
                _ => None,
            }
        }

        fn apply(&mut self, op: Math, mut a: Reg, mut b: Reg) -> Option<Reg> {
            use Math::*;
            if op == Idiv {
                return None;
            }
            if let (Some(x), Some(y)) = (self.literal(a), self.literal(b)) {
                return self.intern(Expr::Literal(op.apply(&[x], &[y])?[0].to_bits()));
            }
            let op = match op {
                Gt | Ge => {
                    std::mem::swap(&mut a, &mut b);
                    if op == Gt { Lt } else { Le }
                }
                Add | Mul | Eq | Ne if b < a => {
                    std::mem::swap(&mut a, &mut b);
                    op
                }
                _ => op,
            };
            self.intern(Expr::Apply(op, a, b))
        }

        fn walk(&mut self, ops: &[Op], stack: &mut Stack) -> Option<()> {
            for op in ops {
                match op {
                    Op::Number(n) => {
                        stack.push(self.intern(Expr::Literal((n.as_f64() as f32).to_bits()))?)?
                    }
                    Op::Math(m) if !m.boolean() => {
                        let b = stack.pop()?;
                        let a = if m.unary() { b } else { stack.pop()? };
                        stack.push(self.apply(*m, a, b)?)?;
                    }
                    _ => shuffle(op, stack, |r| self.literal(r))?,
                }
            }
            Some(())
        }

        fn block(&mut self, ops: &[Op], inputs: usize) -> Option<Block> {
            self.nodes.clear();
            self.ids.clear();
            let mut stack = Stack::new();
            for i in 0..inputs {
                stack.push(self.intern(Expr::Input(i as Reg))?)?;
            }
            if let [head @ .., Op::Math(cmp), Op::If(arms)] = ops {
                if !cmp.boolean() || cmp.unary() {
                    return None;
                }
                self.walk(head, &mut stack)?;
                let b = stack.pop()?;
                let a = stack.pop()?;
                let cond = self.apply(*cmp, a, b)?;
                let mut yes = stack.clone();
                self.walk(&arms.0, &mut yes)?;
                self.walk(&arms.1, &mut stack)?;
                if stack.len() != yes.len() {
                    return None;
                }
                for (dst, &src) in stack.items_mut().iter_mut().zip(yes.items()) {
                    if *dst != src {
                        *dst = self.intern(Expr::Select(cond, src, *dst))?;
                    }
                }
            } else {
                self.walk(ops, &mut stack)?;
            }

            // Mark backwards; no recursion on expression depth. Keep input
            // indices fixed, including inputs whose only use is a pop.
            let mut live = vec![false; self.nodes.len()];
            for &r in stack.items() {
                live[r as usize] = true;
            }
            for (i, e) in self.nodes.iter().enumerate().rev() {
                if live[i] {
                    match *e {
                        Expr::Apply(_, a, b) => {
                            live[a as usize] = true;
                            live[b as usize] = true;
                        }
                        Expr::Select(c, a, b) => {
                            live[c as usize] = true;
                            live[a as usize] = true;
                            live[b as usize] = true;
                        }
                        _ => {}
                    }
                }
            }
            // A shuffle count may also be a live literal. Hoist literals
            // before arithmetic so their first syntactic use doesn't matter.
            let mut regs: Vec<Reg> = (0..self.nodes.len()).map(|i| i as Reg).collect();
            let mut literals: Vec<_> = self
                .nodes
                .iter()
                .enumerate()
                .filter_map(|(i, &e)| match e {
                    Expr::Literal(bits) if live[i] => Some((bits, i)),
                    _ => None,
                })
                .collect();
            literals.sort_unstable();
            let mut code = Vec::new();
            for (bits, i) in literals {
                regs[i] = (inputs + code.len()) as Reg;
                code.push(Expr::Literal(bits));
            }
            for (i, &e) in self.nodes.iter().enumerate().skip(inputs) {
                if live[i] && !matches!(e, Expr::Literal(_)) {
                    regs[i] = (inputs + code.len()) as Reg;
                    let read = |r: Reg| regs[r as usize];
                    code.push(match e {
                        Expr::Apply(m @ (Math::Add | Math::Mul | Math::Eq | Math::Ne), a, b)
                            if read(b) < read(a) =>
                        {
                            Expr::Apply(m, read(b), read(a))
                        }
                        Expr::Apply(m, a, b) => Expr::Apply(m, read(a), read(b)),
                        Expr::Select(c, a, b) => Expr::Select(read(c), read(a), read(b)),
                        _ => unreachable!(),
                    });
                }
            }
            let outputs = stack.items().iter().map(|&r| regs[r as usize]).collect();
            Some(Block {
                inputs,
                code,
                outputs,
            })
        }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct Block {
        inputs: usize,
        code: Vec<Expr>,
        outputs: Vec<Reg>,
    }

    impl Block {
        // Prove that this slot is only ever copied or increased by a
        // positive integer, and that it feeds no other output or guard.
        // A cycle of the other registers then repeats the same increments.
        fn counter(&self, slot: usize) -> bool {
            let mut depends = vec![false; self.inputs];
            depends[slot] = true;
            for &e in &self.code {
                let reads = |r: Reg| depends[r as usize];
                let dependent = match e {
                    Expr::Apply(Math::Add, a, b) if reads(a) && b as usize >= self.inputs => {
                        let Expr::Literal(bits) = self.code[b as usize - self.inputs] else {
                            return false;
                        };
                        let d = f32::from_bits(bits);
                        if !(d > 0.0 && d.fract() == 0.0) {
                            return false;
                        }
                        true
                    }
                    Expr::Apply(_, a, b) if reads(a) || reads(b) => return false,
                    Expr::Select(c, a, b) => {
                        if reads(c) || reads(a) != reads(b) {
                            return false;
                        }
                        reads(a)
                    }
                    _ => false,
                };
                depends.push(dependent);
            }
            self.outputs
                .iter()
                .enumerate()
                .all(|(i, &r)| depends[r as usize] == (i == slot))
        }

        #[inline]
        fn execute(&self, regs: &mut [Values], temp: &mut [Values]) -> Option<()> {
            for (i, e) in self.code.iter().enumerate() {
                let r = |v: Reg| &regs[v as usize];
                regs[self.inputs + i] = match *e {
                    Expr::Input(_) => unreachable!(),
                    Expr::Literal(bits) => [f32::from_bits(bits); LANES],
                    Expr::Apply(m, a, b) => m.apply(r(a), r(b))?,
                    Expr::Select(c, a, b) => {
                        // Resolve all three registers first. A conditional
                        // bounds check inside the select forces scalar branches
                        // instead of a vector blend for every lane.
                        let (cond, yes, no) = (r(c), r(a), r(b));
                        array::from_fn(|i| if cond[i] != 0.0 { yes[i] } else { no[i] })
                    }
                };
            }
            // Labels can be a permutation, so read all before writing.
            for (i, &r) in self.outputs.iter().enumerate() {
                if i != r as usize {
                    temp[i] = regs[r as usize];
                }
            }
            for (i, &r) in self.outputs.iter().enumerate() {
                if i != r as usize {
                    regs[i] = temp[i];
                }
            }
            Some(())
        }
    }

    // Brent's power-of-two checkpoints, independently per sample. Refill
    // finished lanes from the span: a slow sample must not keep all of its
    // neighbours running. No history table or convergence tolerance.
    struct Loop<'a> {
        blocks: &'a [Block],
        count: usize,
        counters: &'a [usize],
        varying: &'a [usize],
    }

    impl Loop<'_> {
        fn run(
            &self,
            data: &mut [f32],
            stride: usize,
            regs: &mut [Values],
            temp: &mut [Values],
        ) -> Option<()> {
            let n = self.blocks[0].inputs;
            let mut saved = vec![[0.0f32; LANES]; n];
            let mut jobs = [usize::MAX; LANES];
            let mut end = [0u64; LANES];
            let mut checkpoint = [0u64; LANES];
            let mut period = [1u64; LANES];
            let mut next = 0;
            let mut live = 0;
            let mut step = 0;
            let mut changed = [0u32; LANES];
            loop {
                for i in 0..LANES {
                    if jobs[i] != usize::MAX {
                        if step < end[i] && changed[i] == 0 {
                            let length = step - checkpoint[i];
                            let cycles = (end[i] - step) / length;
                            // All intervening sums must be exact, not just
                            // the last. Monotone integers up to 2^24 are.
                            let final_value = |r: usize| {
                                let base = saved[r][i] as f64;
                                let now = regs[r][i] as f64;
                                let last = now + (now - base) * cycles as f64;
                                (base.is_sign_positive()
                                    && base.fract() == 0.0
                                    && last <= (1 << 24) as f64)
                                    .then_some(last as f32)
                            };
                            if cycles != 0
                                && self.counters.iter().all(|&r| final_value(r).is_some())
                            {
                                for &r in self.counters {
                                    let base = saved[r][i] as f64;
                                    let now = regs[r][i] as f64;
                                    regs[r][i] = (now + (now - base) * cycles as f64) as f32;
                                }
                                end[i] -= cycles * length;
                            }
                        }
                        if step == end[i] {
                            let offset = jobs[i];
                            for r in 0..n {
                                data[offset + r] = regs[r][i];
                            }
                            live -= 1;
                            jobs[i] = usize::MAX;
                        } else if step - checkpoint[i] == period[i] {
                            checkpoint[i] = step;
                            period[i] *= 2;
                            for r in 0..n {
                                saved[r][i] = regs[r][i];
                            }
                        }
                    }
                    if jobs[i] == usize::MAX && next < data.len() {
                        jobs[i] = next;
                        live += 1;
                        end[i] = step + self.count as u64;
                        checkpoint[i] = step;
                        period[i] = 1;
                        for r in 0..n {
                            regs[r][i] = data[next + r];
                            saved[r][i] = regs[r][i];
                        }
                        next += stride;
                    }
                }
                if live == 0 {
                    return Some(());
                }
                for block in self.blocks {
                    block.execute(regs, temp)?;
                }
                changed.fill(0);
                for &r in self.varying {
                    for i in 0..LANES {
                        changed[i] |= regs[r][i].to_bits() ^ saved[r][i].to_bits();
                    }
                }
                step += 1;
            }
        }
    }

    // Fuse a bounded integer dot-product term with its reduction. Every
    // intermediate (including the nearest multiple) must be exactly
    // representable in binary32. Otherwise keep the ordinary f32 operations.
    use crate::encode::{ModularSpan, Product, SquareChain};
    impl Product {
        fn compile(
            block: &Block,
            bounds: &mut [Option<(f32, bool)>],
            map: &mut [Reg],
        ) -> Option<Self> {
            let n = block.inputs;
            if block.outputs.len() != n {
                return None;
            }
            let expr = |r: Reg| block.code.get((r as usize).checked_sub(n)?).copied();
            let (&last, rest) = block.outputs.split_last()?;
            let Expr::Apply(Math::Mod, sum, divisor) = expr(last)? else {
                return None;
            };
            let Expr::Literal(bits) = expr(divisor)? else {
                return None;
            };
            let divisor = f32::from_bits(bits);
            // Collect a product, an addend and optional constant bias in
            // any order. The range proof below licenses reassociation only
            // for these integers. Reject a shared subtree rather than
            // expanding its DAG into a potentially exponential sum.
            let mut todo = vec![sum];
            let mut mul = None;
            let mut add = None;
            let mut bias = -0.0f32;
            let mut visited = vec![false; block.code.len()];
            while let Some(r) = todo.pop() {
                if (r as usize) < n {
                    if add.replace(r).is_some() {
                        return None;
                    }
                    continue;
                }
                if std::mem::replace(&mut visited[r as usize - n], true) {
                    return None;
                }
                match expr(r)? {
                    Expr::Apply(Math::Add, a, b) => todo.extend([a, b]),
                    Expr::Apply(Math::Mul, a, b) if mul.is_none() => mul = Some((a, b)),
                    Expr::Literal(bits) => {
                        let k = f32::from_bits(bits);
                        if !(k >= 0.0 && k.fract() == 0.0) {
                            return None;
                        }
                        bias += k;
                    }
                    _ => return None,
                }
            }
            let (a, b) = mul?;
            let add = add?;
            let upper = |r: Reg| match bounds.get(r as usize)? {
                Some((x, true)) => Some(*x as f64),
                _ => None,
            };
            let max = upper(a)? * upper(b)? + upper(add)? + bias as f64;
            if !(divisor > 0.0
                && divisor.fract() == 0.0
                && max + divisor as f64 <= (1 << 24) as f64
                && max < (1 << 22) as f64 * divisor as f64)
            {
                return None;
            }
            let mut free = [true; STACK_SIZE];
            for &r in rest {
                if r as usize >= n || !free[r as usize] {
                    return None;
                }
                free[r as usize] = false;
            }
            let dest = map[free.iter().position(|&v| v)?];
            let product = Self {
                a: map[a as usize],
                b: map[b as usize],
                add: map[add as usize],
                dest,
                bias,
                divisor,
                reciprocal: divisor.recip(),
            };
            let mut next = [0; STACK_SIZE];
            let mut maxima = [None; STACK_SIZE];
            for (i, &r) in rest.iter().enumerate() {
                next[i] = map[r as usize];
                maxima[i] = bounds[r as usize];
            }
            next[n - 1] = dest;
            maxima[n - 1] = Some((divisor - 1.0, true));
            map.copy_from_slice(&next[..n]);
            bounds.copy_from_slice(&maxima[..n]);
            Some(product)
        }
    }

    #[derive(Debug)]
    enum Stage {
        Run {
            blocks: Vec<Block>,
            count: usize,
            counters: Vec<usize>,
            varying: Vec<usize>,
        },
        Products {
            terms: Vec<Product>,
            chain: Option<SquareChain>,
            order: Vec<Reg>,
        },
    }

    #[derive(Debug)]
    pub(super) struct Plan {
        stages: Vec<Stage>,
        registers: usize,
        outputs: usize,
    }

    impl Plan {
        pub(super) fn lower(ops: &[Op], domain: &[Interval], outputs: usize) -> Option<Self> {
            // Short scalar expressions already have a zero-shuffle batch
            // implementation. A repeated region needs at least two joins.
            if ops
                .iter()
                .filter(|op| matches!(op, Op::If(_) | Op::Math(Math::Mod)))
                .nth(1)
                .is_none()
            {
                return None;
            }
            let mut builder = Builder::default();
            let mut stages = Vec::new();
            let mut n = domain.len();
            let mut registers = n;
            let mut bounds = domain
                .iter()
                .map(|d| {
                    if d.min >= 0.0 && d.min <= d.max && d.max.is_finite() {
                        Some((d.max, false))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let mut start = 0;
            let mut optimized = false;
            for (i, op) in ops.iter().enumerate() {
                if !matches!(op, Op::If(_) | Op::Math(Math::Mod)) && i + 1 != ops.len() {
                    continue;
                }
                let block = builder.block(&ops[start..=i], n)?;
                registers = registers.max(n + block.code.len()).max(block.outputs.len());
                start = i + 1;
                if matches!(op, Op::Math(Math::Mod)) {
                    let mut initial = Vec::new();
                    let order = match stages.last_mut() {
                        Some(Stage::Products { order, .. }) => order,
                        _ => {
                            initial = (0..n as Reg).collect::<Vec<_>>();
                            &mut initial
                        }
                    };
                    if let Some(term) = Product::compile(&block, &mut bounds, order) {
                        optimized = true;
                        if let Some(Stage::Products { terms, .. }) = stages.last_mut() {
                            terms.push(term);
                        } else {
                            stages.push(Stage::Products {
                                terms: vec![term],
                                chain: None,
                                order: initial,
                            });
                        }
                        continue;
                    }
                }
                let mut limits = bounds;
                for e in &block.code {
                    let bound = (|| {
                        let (max, integer) = match *e {
                            Expr::Literal(bits) => {
                                let x = f32::from_bits(bits);
                                (x, x.fract() == 0.0)
                            }
                            Expr::Apply(op, a, b) => {
                                let (x, ix) = limits[a as usize]?;
                                let (y, iy) = limits[b as usize]?;
                                match op {
                                    Math::Cvi | Math::Truncate => (x.trunc(), true),
                                    Math::Add => (x + y, ix && iy),
                                    Math::Mul => (x * y, ix && iy),
                                    Math::Mod
                                        if b as usize >= n
                                            && matches!(
                                                block.code[b as usize - n],
                                                Expr::Literal(_)
                                            )
                                            && y > 0.0 =>
                                    {
                                        (y, ix && iy)
                                    }
                                    _ => return None,
                                }
                            }
                            _ => return None,
                        };
                        (max >= 0.0 && max.is_finite()).then_some((max, integer))
                    })();
                    limits.push(bound);
                }
                bounds = block.outputs.iter().map(|&r| limits[r as usize]).collect();
                n = block.outputs.len();
                stages.push(Stage::Run {
                    blocks: vec![block],
                    count: 1,
                    counters: vec![],
                    varying: vec![],
                });
            }
            if n < outputs {
                return None;
            }
            // Find the next identical stack transition, then verify complete
            // periods structurally. Consume each candidate as one straight-line
            // region even on a mismatch, so near repeats cannot cause quadratic
            // compilation. Only equal-width joins can be loop back edges.
            fn step(stage: &Stage) -> Option<&Block> {
                match stage {
                    Stage::Run { blocks, .. } if blocks[0].inputs == blocks[0].outputs.len() => {
                        Some(&blocks[0])
                    }
                    _ => None,
                }
            }
            let mut periods = vec![1; stages.len()];
            let mut next = FxHashMap::default();
            for (i, stage) in stages.iter().enumerate().rev() {
                if let Some(block) = step(stage) {
                    if let Some(j) = next.insert(block, i) {
                        periods[i] = j - i;
                    }
                } else {
                    next.clear();
                }
            }
            drop(next);
            let mut merged = Vec::new();
            let mut it = stages.into_iter();
            while let Some(stage) = it.next() {
                let Stage::Run { mut blocks, .. } = stage else {
                    merged.push(stage);
                    continue;
                };
                let mut count = 1;
                if blocks[0].inputs == blocks[0].outputs.len() {
                    let period = periods[periods.len() - it.len() - 1];
                    for part in it.by_ref().take(period - 1) {
                        let Stage::Run { blocks: more, .. } = part else {
                            unreachable!()
                        };
                        blocks.extend(more);
                    }
                    while it
                        .as_slice()
                        .get(..blocks.len())
                        .is_some_and(|s| s.iter().zip(&blocks).all(|(a, b)| step(a) == Some(b)))
                    {
                        it.by_ref().take(blocks.len()).for_each(drop);
                        count += 1;
                    }
                }
                optimized |= count > 1;
                let (counters, varying) = (0..blocks[0].inputs)
                    .filter(|&r| count > 1 && blocks.iter().any(|b| b.outputs[r] as usize != r))
                    .partition(|&r| blocks.iter().all(|b| b.counter(r)));
                merged.push(Stage::Run {
                    blocks,
                    count,
                    counters,
                    varying,
                });
            }
            for stage in &mut merged {
                if let Stage::Products { terms, chain, .. } = stage {
                    *chain = SquareChain::compile(terms);
                }
            }
            optimized.then_some(Self {
                stages: merged,
                registers,
                outputs,
            })
        }

        pub(super) fn eval(
            &self,
            input: &[f32],
            output: &mut [f32],
            domain: &[Interval],
            range: &[Interval],
        ) -> Option<()> {
            let mut regs = vec![[0.0; LANES]; self.registers];
            let stride = self.registers.min(STACK_SIZE);
            let mut temp = vec![[0.0; LANES]; stride];
            // Bound the work queue even when callers submit an entire image.
            let mut data = vec![0.0; (input.len() / domain.len()).min(128 * LANES) * stride];
            for (src, dst) in input
                .chunks(domain.len() * 128 * LANES)
                .zip(output.chunks_mut(range.len() * 128 * LANES))
            {
                let data = &mut data[..src.len() / domain.len() * stride];
                for (row, values) in src
                    .chunks_exact(domain.len())
                    .zip(data.chunks_exact_mut(stride))
                {
                    for (j, &v) in row.iter().enumerate() {
                        values[j] = domain[j].clamp(v);
                    }
                }
                let mut n = domain.len();
                for stage in &self.stages {
                    if let Stage::Run {
                        blocks,
                        count,
                        counters,
                        varying,
                    } = stage
                        && *count > 1
                    {
                        Loop {
                            blocks,
                            count: *count,
                            counters,
                            varying,
                        }
                        .run(data, stride, &mut regs, &mut temp)?;
                        continue;
                    }
                    if let Stage::Products { terms, order, chain } = stage {
                        let mut wide = vec![[0.0; 128]; n];
                        for batch in data.chunks_mut(stride * 128) {
                            for (i, values) in batch.chunks_exact(stride).enumerate() {
                                for r in 0..n {
                                    wide[r][i] = values[r];
                                }
                            }
                            ModularSpan {
                                terms,
                                chain: chain.as_ref(),
                                regs: &mut wide,
                            }
                            .dispatch();
                            for (i, values) in batch.chunks_exact_mut(stride).enumerate() {
                                for (r, &src) in order.iter().enumerate() {
                                    values[r] = wide[src as usize][i];
                                }
                            }
                        }
                        continue;
                    }
                    let mut outputs = n;
                    for batch in data.chunks_mut(stride * LANES) {
                        for (i, values) in batch.chunks_exact(stride).enumerate() {
                            for r in 0..n {
                                regs[r][i] = values[r];
                            }
                        }
                        if let Stage::Run { blocks, .. } = stage {
                            for block in blocks {
                                block.execute(&mut regs, &mut temp)?;
                                outputs = block.outputs.len();
                            }
                        }
                        for (i, values) in batch.chunks_exact_mut(stride).enumerate() {
                            for r in 0..outputs {
                                values[r] = regs[r][i];
                            }
                        }
                    }
                    n = outputs;
                }
                for (values, row) in data
                    .chunks_exact(stride)
                    .zip(dst.chunks_exact_mut(range.len()))
                {
                    for (j, v) in row.iter_mut().enumerate() {
                        *v = range[j].clamp(values[n - self.outputs + j]);
                    }
                }
            }
            Some(())
        }
    }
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
