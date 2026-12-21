//! Run the stack machine once on symbolic operands. Shuffles become aliases,
//! arithmetic works on arrays of samples, and compatible branches join with
//! per-lane selects. A dynamic stack shape leaves the original program intact.
use super::{ArgumentsStack, Math, PostScriptOp, STACK_SIZE, shuffle};
use crate::function::Interval;
use std::array;

type Reg = u16;
type Stack = ArgumentsStack<Slot, STACK_SIZE>;
const LANES: usize = 64;

#[derive(Clone, Copy, Default)]
struct Slot {
    reg: Option<Reg>,
    value: f32,
    boolean: bool,
}

impl Slot {
    fn literal(value: f32, boolean: bool) -> Self {
        Self {
            reg: None,
            value,
            boolean,
        }
    }

    fn register(reg: Reg, boolean: bool) -> Self {
        Self {
            reg: Some(reg),
            value: 0.0,
            boolean,
        }
    }

    fn constant(self) -> Option<f32> {
        self.reg.is_none().then_some(self.value)
    }
}

#[derive(Debug, Clone, Copy)]
enum Instruction {
    Load(f32, Reg),
    Apply(Math, Reg, Reg, Reg),
    Select(Reg, Reg, Reg, Reg),
}

#[derive(Debug)]
pub(super) struct Program {
    code: Vec<Instruction>,
    registers: usize,
    outputs: Vec<Reg>,
}

impl Program {
    pub(super) fn lower(ops: &[PostScriptOp], domain: &[Interval], outputs: usize) -> Option<Self> {
        let mut compiler = Compiler::default();
        let mut stack = Stack::new();
        for _ in domain {
            let reg = compiler.allocate(&stack)?;
            stack.push(Slot::register(reg, false))?;
        }
        compiler.walk(ops, &mut stack)?;
        let start = stack.len().checked_sub(outputs)?;
        let outputs = stack.items()[start..]
            .iter()
            .map(|&v| compiler.hold(&stack, v))
            .collect::<Option<_>>()?;
        Some(Self {
            code: compiler.code,
            registers: compiler.registers,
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
        for (src, dst) in input
            .chunks(LANES * domain.len())
            .zip(output.chunks_mut(LANES * range.len()))
        {
            for (sample, values) in src.chunks_exact(domain.len()).enumerate() {
                for (i, v) in values.iter().enumerate() {
                    regs[i][sample] = domain[i].clamp(*v);
                }
            }
            // Inactive lanes must not spuriously fail checked operations.
            let samples = src.len() / domain.len();
            if samples < LANES {
                for input in &mut regs[..domain.len()] {
                    let first = input[0];
                    input[samples..].fill(first);
                }
            }
            for &instruction in &self.code {
                match instruction {
                    Instruction::Load(value, out) => regs[out as usize].fill(value),
                    Instruction::Apply(op, a, b, out) => {
                        regs[out as usize] = op.apply(&regs[a as usize], &regs[b as usize])?;
                    }
                    Instruction::Select(test, yes, no, out) => {
                        let test = &regs[test as usize];
                        let yes = &regs[yes as usize];
                        let no = &regs[no as usize];
                        regs[out as usize] =
                            array::from_fn(|i| if test[i] != 0.0 { yes[i] } else { no[i] });
                    }
                }
            }
            for (sample, values) in dst.chunks_exact_mut(range.len()).enumerate() {
                for (i, v) in values.iter_mut().enumerate() {
                    *v = range[i].clamp(regs[self.outputs[i] as usize][sample]);
                }
            }
        }
        Some(())
    }
}

#[derive(Default)]
struct Compiler {
    code: Vec<Instruction>,
    registers: usize,
    // Registers still needed across an instruction or the other arm of a branch.
    held: Vec<Reg>,
}

impl Compiler {
    // Reuse dead slots as we go. Scratch space depends on live values, not
    // program length. A register number that doesn't fit falls back to scalar.
    fn allocate(&mut self, stack: &Stack) -> Option<Reg> {
        let reg = (0..=Reg::MAX)
            .find(|r| !self.held.contains(r) && !stack.items().iter().any(|s| s.reg == Some(*r)))?;
        self.registers = self.registers.max(reg as usize + 1);
        Some(reg)
    }

    fn hold(&mut self, stack: &Stack, v: Slot) -> Option<Reg> {
        let reg = match v.reg {
            Some(r) => r,
            None => {
                let r = self.allocate(stack)?;
                self.code.push(Instruction::Load(v.value, r));
                r
            }
        };
        self.held.push(reg);
        Some(reg)
    }

    fn walk(&mut self, ops: &[PostScriptOp], stack: &mut Stack) -> Option<()> {
        for op in ops {
            match op {
                PostScriptOp::Number(n) => stack.push(Slot::literal(n.as_f64() as f32, false))?,
                PostScriptOp::True => stack.push(Slot::literal(1.0, true))?,
                PostScriptOp::False => stack.push(Slot::literal(0.0, true))?,
                PostScriptOp::Math(op) => {
                    let b = *stack.last()?;
                    let a = if op.unary() {
                        b
                    } else {
                        *stack.at(stack.len().checked_sub(2)?)?
                    };
                    let op = op.typed(a.boolean || b.boolean);
                    let result = if let (Some(x), Some(y)) = (a.constant(), b.constant()) {
                        Slot::literal(op.apply(&[x], &[y])?[0], op.boolean())
                    } else {
                        let mark = self.held.len();
                        let x = self.hold(stack, a)?;
                        let y = self.hold(stack, b)?;
                        let dest = self.allocate(stack)?;
                        self.code.push(Instruction::Apply(op, x, y, dest));
                        self.held.truncate(mark);
                        Slot::register(dest, op.boolean())
                    };
                    stack.pop()?;
                    if !op.unary() {
                        stack.pop()?;
                    }
                    stack.push(result)?;
                }
                PostScriptOp::If(branches) => {
                    let test = stack.pop()?;
                    if let Some(value) = test.constant() {
                        self.walk(
                            if value != 0.0 {
                                &branches.0
                            } else {
                                &branches.1
                            },
                            stack,
                        )?;
                    } else {
                        self.branch(test, &branches.0, &branches.1, stack)?;
                    }
                }
                _ => shuffle(op, stack, Slot::constant)?,
            }
        }
        Some(())
    }

    fn branch(
        &mut self,
        test: Slot,
        yes: &[PostScriptOp],
        no: &[PostScriptOp],
        stack: &mut Stack,
    ) -> Option<()> {
        let mark = self.held.len();
        let cond = self.hold(stack, test)?;
        self.held.extend(stack.items().iter().filter_map(|v| v.reg));
        let mut left = Box::new(stack.clone());
        self.walk(yes, &mut left)?;
        self.held.extend(left.items().iter().filter_map(|v| v.reg));
        self.walk(no, stack)?;
        if left.len() != stack.len() {
            return None;
        }
        for (i, &a) in left.items().iter().enumerate() {
            let b = *stack.at(i)?;
            if a.boolean != b.boolean {
                return None;
            }
            if a.reg == b.reg && a.value.to_bits() == b.value.to_bits() {
                continue;
            }
            let temps = self.held.len();
            let x = self.hold(stack, a)?;
            let y = self.hold(stack, b)?;
            let dest = self.allocate(stack)?;
            self.code.push(Instruction::Select(cond, x, y, dest));
            self.held.truncate(temps);
            stack.items_mut()[i] = Slot::register(dest, a.boolean);
        }
        self.held.truncate(mark);
        Some(())
    }
}
