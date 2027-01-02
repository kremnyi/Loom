use super::lives::{Edge, Lives};
use super::*;
use crate::{Binary as B, Intrinsic as I, Scalar as S, Unary as U};

const MOST_INLINED: usize = 4096;
const MOST_CLEARED: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum FastOp {
    Copy1,
    Copy2,
    Copy3,
    Copy4,
    AddF,
    SubF,
    MulF,
    DivF,
    NegF,
    MinF,
    MaxF,
    ClampF,
    MixF,
    StepF,
    SmoothstepF,
    FmaF,
    SinF,
    CosF,
    SinCosF,
    SqrtF,
    RsqrtF,
    AbsF,
    FloorF,
    CeilF,
    FractF,
    SaturateF,
    SignF,
    ExpF,
    LogF,
    PowF,
    FmodF,
    ModF,
    Select,
    LtF,
    LeF,
    GtF,
    GeF,
    AddI,
    SubI,
    MulI,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    ShrI,
    DivU,
    RemU,
    FToI,
    IToF,
    Dot2,
    Length2,
    Distance2,
    Dot3,
    Length3,
    Distance3,
    Normalize2,
    Normalize3,
    Branch,
    Jump,
    Gate,
    Loop,
    Clear,
    Fallback,
    Eval,
    Sample,
    Return,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Fast {
    op: FastOp,
    dst: u16,
    a: u16,
    b: u16,
    c: u16,
    d: u16,
}

#[inline(always)]
fn least(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

#[inline(always)]
fn most(a: f32, b: f32) -> f32 {
    if b >= a { b } else { a }
}

#[inline(always)]
fn clamp(a: f32, b: f32, c: f32) -> f32 {
    least(most(a, b), c)
}

#[inline(always)]
fn add_f(x: f32, y: f32) -> f32 {
    #[cfg(target_arch = "aarch64")]
    {
        x + y
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        if x.is_nan() { f32::from_bits(x.to_bits() | 0x400000) } else { x + y }
    }
}

#[inline(always)]
fn mul_f(x: f32, y: f32) -> f32 {
    #[cfg(target_arch = "aarch64")]
    {
        x * y
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        if x.is_nan() { f32::from_bits(x.to_bits() | 0x400000) } else { x * y }
    }
}

fn lower_simple(op: &Op, pc: usize) -> Fast {
    let fallback = Fast { op: FastOp::Fallback, dst: 0, a: pc as u16, b: (pc + 1) as u16, c: 0, d: 0 };
    match *op {
        Op::Store(dst, src, 1) => Fast { op: FastOp::Copy1, dst: dst as u16, a: src as u16, b: 0, c: 0, d: 0 },
        Op::Store(dst, src, 2) => Fast { op: FastOp::Copy2, dst: dst as u16, a: src as u16, b: 0, c: 0, d: 0 },
        Op::Store(dst, src, 3) => Fast { op: FastOp::Copy3, dst: dst as u16, a: src as u16, b: 0, c: 0, d: 0 },
        Op::Store(dst, src, 4) => Fast { op: FastOp::Copy4, dst: dst as u16, a: src as u16, b: 0, c: 0, d: 0 },
        Op::Eval(k, dst, [a, b, c]) => {
            let fop = match k {
                Kernel::Copy => FastOp::Copy1,
                Kernel::Select => FastOp::Select,
                Kernel::Unary(U::Negate, S::Float) => FastOp::NegF,
                Kernel::Convert(S::Float, S::Int) => FastOp::FToI,
                Kernel::Convert(S::Int, S::Float) => FastOp::IToF,
                Kernel::Binary(B::Add, S::Float) => FastOp::AddF,
                Kernel::Binary(B::Subtract, S::Float) => FastOp::SubF,
                Kernel::Binary(B::Multiply, S::Float) => FastOp::MulF,
                Kernel::Binary(B::Divide, S::Float) => FastOp::DivF,
                Kernel::Binary(B::Less, S::Float) => FastOp::LtF,
                Kernel::Binary(B::LessEqual, S::Float) => FastOp::LeF,
                Kernel::Binary(B::Greater, S::Float) => FastOp::GtF,
                Kernel::Binary(B::GreaterEqual, S::Float) => FastOp::GeF,
                Kernel::Intrinsic(I::Min, S::Float) => FastOp::MinF,
                Kernel::Intrinsic(I::Max, S::Float) => FastOp::MaxF,
                Kernel::Intrinsic(I::Clamp, S::Float) => FastOp::ClampF,
                Kernel::Intrinsic(I::Mix, S::Float) => FastOp::MixF,
                Kernel::Intrinsic(I::Step, S::Float) => FastOp::StepF,
                Kernel::Intrinsic(I::Smoothstep, S::Float) => FastOp::SmoothstepF,
                Kernel::Intrinsic(I::Fma, S::Float) => FastOp::FmaF,
                Kernel::Intrinsic(I::Sin, S::Float) => FastOp::SinF,
                Kernel::Intrinsic(I::Cos, S::Float) => FastOp::CosF,
                Kernel::Intrinsic(I::Sqrt, S::Float) => FastOp::SqrtF,
                Kernel::Intrinsic(I::Rsqrt, S::Float) => FastOp::RsqrtF,
                Kernel::Intrinsic(I::Abs, S::Float) => FastOp::AbsF,
                Kernel::Intrinsic(I::Floor, S::Float) => FastOp::FloorF,
                Kernel::Intrinsic(I::Ceil, S::Float) => FastOp::CeilF,
                Kernel::Intrinsic(I::Fract, S::Float) => FastOp::FractF,
                Kernel::Intrinsic(I::Saturate, S::Float) => FastOp::SaturateF,
                Kernel::Intrinsic(I::Sign, S::Float) => FastOp::SignF,
                Kernel::Intrinsic(I::Exp, S::Float) => FastOp::ExpF,
                Kernel::Intrinsic(I::Log, S::Float) => FastOp::LogF,
                Kernel::Intrinsic(I::Pow, S::Float) => FastOp::PowF,
                Kernel::Intrinsic(I::Fmod, S::Float) => FastOp::FmodF,
                Kernel::Intrinsic(I::Mod, S::Float) => FastOp::ModF,
                Kernel::Binary(B::Add, S::Int | S::Uint) => FastOp::AddI,
                Kernel::Binary(B::Subtract, S::Int | S::Uint) => FastOp::SubI,
                Kernel::Binary(B::Multiply, S::Int | S::Uint) => FastOp::MulI,
                Kernel::Binary(B::BitAnd, _) => FastOp::BitAnd,
                Kernel::Binary(B::BitOr, _) => FastOp::BitOr,
                Kernel::Binary(B::BitXor, _) => FastOp::BitXor,
                Kernel::Binary(B::ShiftLeft, _) => FastOp::Shl,
                Kernel::Binary(B::ShiftRight, S::Int) => FastOp::ShrI,
                Kernel::Binary(B::Divide, S::Uint) => FastOp::DivU,
                Kernel::Binary(B::Remainder, S::Uint) => FastOp::RemU,
                _ => return fallback,
            };
            Fast { op: fop, dst: dst as u16, a: a as u16, b: b as u16, c: c as u16, d: 0 }
        }
        Op::Geometry(I::Dot, dst, [a, b, _], 2) => {
            Fast { op: FastOp::Dot2, dst: dst as u16, a: a as u16, b: (a + 1) as u16, c: b as u16, d: (b + 1) as u16 }
        }
        Op::Geometry(I::Length, dst, [a, _, _], 2) => {
            Fast { op: FastOp::Length2, dst: dst as u16, a: a as u16, b: (a + 1) as u16, c: 0, d: 0 }
        }
        Op::Geometry(I::Distance, dst, [a, b, _], 2) => Fast {
            op: FastOp::Distance2,
            dst: dst as u16,
            a: a as u16,
            b: (a + 1) as u16,
            c: b as u16,
            d: (b + 1) as u16,
        },
        Op::Result => Fast { op: FastOp::Return, dst: 0, a: 0, b: 0, c: 0, d: 0 },
        _ => fallback,
    }
}

fn input_count(op: FastOp) -> usize {
    match op {
        FastOp::Copy1
        | FastOp::NegF
        | FastOp::FToI
        | FastOp::IToF
        | FastOp::SinF
        | FastOp::CosF
        | FastOp::SqrtF
        | FastOp::RsqrtF
        | FastOp::AbsF
        | FastOp::FloorF
        | FastOp::CeilF
        | FastOp::FractF
        | FastOp::SaturateF
        | FastOp::SignF
        | FastOp::ExpF
        | FastOp::LogF => 1,
        FastOp::AddF
        | FastOp::SubF
        | FastOp::MulF
        | FastOp::DivF
        | FastOp::LtF
        | FastOp::LeF
        | FastOp::GtF
        | FastOp::GeF
        | FastOp::MinF
        | FastOp::MaxF
        | FastOp::StepF
        | FastOp::PowF
        | FastOp::FmodF
        | FastOp::ModF
        | FastOp::AddI
        | FastOp::SubI
        | FastOp::MulI
        | FastOp::BitAnd
        | FastOp::BitOr
        | FastOp::BitXor
        | FastOp::Shl
        | FastOp::ShrI
        | FastOp::DivU
        | FastOp::RemU
        | FastOp::Length2 => 2,
        FastOp::Select | FastOp::ClampF | FastOp::MixF | FastOp::SmoothstepF | FastOp::FmaF => 3,
        FastOp::Dot2 | FastOp::Distance2 => 4,
        _ => 0,
    }
}

struct Aliases {
    sources: Vec<u16>,
    moved: Vec<u16>,
}

impl Aliases {
    fn new(num_regs: usize) -> Self {
        Self { sources: (0..num_regs as u16).collect(), moved: Vec::new() }
    }

    fn of(&self, register: u16) -> u16 {
        self.sources[register as usize]
    }

    fn write(&mut self, target: u16, source: u16) {
        let sources = &mut self.sources;
        self.moved.retain(|&register| {
            let is_kept = register != target && sources[register as usize] != target;
            if !is_kept {
                sources[register as usize] = register;
            }
            is_kept
        });
        if source != target {
            sources[target as usize] = source;
            self.moved.push(target);
        }
    }

    fn clear(&mut self) {
        for register in self.moved.drain(..) {
            self.sources[register as usize] = register;
        }
    }
}

struct Needs {
    marks: Vec<(u32, bool)>,
    round: u32,
    others: bool,
}

impl Needs {
    fn new(num_regs: usize) -> Self {
        Self { marks: vec![(0, false); num_regs], round: 0, others: false }
    }

    fn begin(&mut self, others: bool) {
        self.round += 1;
        self.others = others;
    }

    fn set(&mut self, register: u16, is_needed: bool) {
        self.marks[register as usize] = (self.round, is_needed);
    }

    fn has(&self, register: u16) -> bool {
        let (round, is_needed) = self.marks[register as usize];
        if round == self.round { is_needed } else { self.others }
    }
}

struct Compiler<'a> {
    code: &'a [Op],
    frames: &'a [Frame],
    lives: Lives<'a>,
    aliases: Aliases,
    needs: Needs,
    uses: Vec<u32>,
    callers: Vec<usize>,
    block: Vec<Fast>,
    out: Vec<Fast>,
}

fn is_needed(lives: &Lives<'_>, callers: &[usize], edge: Edge, register: u16) -> bool {
    lives.has(edge, register as usize) || callers.iter().any(|&pc| lives.has(Edge::Called(pc), register as usize))
}

impl Compiler<'_> {
    fn flush(&mut self, edge: Edge) {
        let Self { code, frames, lives, aliases, needs, uses, callers, block, out, .. } = self;
        if block.is_empty() {
            return;
        }
        let mut expanded = Vec::with_capacity(block.len() + 8);
        let registers = uses.len();
        let is_out = |register: u16| is_needed(lives, callers, edge, register);
        let each_read = |step: &Fast, visit: &mut dyn FnMut(u16)| {
            if step.op == FastOp::Fallback {
                let ranges = code[step.a as usize].reads(frames);
                ranges.for_each(|range| (range.start..range.end.min(registers)).for_each(|r| visit(r as u16)))
            } else {
                [step.a, step.b, step.c, step.d][..input_count(step.op)].iter().for_each(|&r| visit(r))
            }
        };
        let target = |step: &Fast| match step.op {
            FastOp::Fallback => match code[step.a as usize] {
                Op::Eval(_, dst, _) => Some(dst as u16),
                _ => None,
            },
            op => (input_count(op) > 0).then_some(step.dst),
        };
        for &step in block.iter() {
            match step.op {
                FastOp::Copy1 | FastOp::Copy2 | FastOp::Copy3 | FastOp::Copy4 => {
                    let n = match step.op {
                        FastOp::Copy1 => 1,
                        FastOp::Copy2 => 2,
                        FastOp::Copy3 => 3,
                        _ => 4,
                    };
                    let mut srcs = [0u16; 4];
                    for k in 0..n {
                        srcs[k] = aliases.of(step.a + k as u16);
                    }
                    if (1..n).any(|k| (step.dst..step.dst + k as u16).contains(&srcs[k])) {
                        srcs = std::array::from_fn(|k| step.a + k as u16);
                    }
                    for k in 0..n {
                        let dst = step.dst + k as u16;
                        let src = srcs[k];
                        if dst != src {
                            expanded.push(Fast { op: FastOp::Copy1, dst, a: src, b: 0, c: 0, d: 0 });
                        }
                        aliases.write(dst, src);
                    }
                }
                FastOp::Fallback => {
                    expanded.push(step);
                    match code[step.a as usize].writes() {
                        Some(targets) => {
                            for target in targets.filter(|&r| r < registers) {
                                aliases.write(target as u16, target as u16);
                            }
                        }
                        None => aliases.clear(),
                    }
                }
                _ => {
                    let mut s = step;
                    let n = input_count(s.op);
                    if n >= 1 {
                        s.a = aliases.of(s.a);
                    }
                    if n >= 2 {
                        s.b = aliases.of(s.b);
                    }
                    if n >= 3 {
                        s.c = aliases.of(s.c);
                    }
                    if n >= 4 {
                        s.d = aliases.of(s.d);
                    }
                    if n > 0 {
                        aliases.write(s.dst, s.dst);
                    }
                    expanded.push(s);
                }
            }
        }

        aliases.clear();

        needs.begin(true);
        for dst in expanded.iter().filter_map(target).filter(|&dst| !is_out(dst)) {
            needs.set(dst, false);
        }
        let mut kept = Vec::with_capacity(expanded.len());
        for &step in expanded.iter().rev() {
            if let Some(dst) = target(&step) {
                if !needs.has(dst) {
                    continue;
                }
                needs.set(dst, false);
            }
            each_read(&step, &mut |r| {
                needs.set(r, true);
                uses[r as usize] += 1
            });
            kept.push(step);
        }
        kept.reverse();

        let mut joined: Vec<Fast> = Vec::with_capacity(kept.len());
        for &step in &kept {
            if step.op == FastOp::Copy1 && uses[step.a as usize] == 1 && !is_out(step.a) {
                let mut fused_copy = false;
                let min_k = joined.len().saturating_sub(4);
                for k in (min_k..joined.len()).rev() {
                    let prev = joined[k];
                    let n = input_count(prev.op);
                    if n == 0 {
                        break;
                    }
                    let reads_dst = (n >= 1 && prev.a == step.dst)
                        || (n >= 2 && prev.b == step.dst)
                        || (n >= 3 && prev.c == step.dst)
                        || (n >= 4 && prev.d == step.dst);
                    if prev.dst == step.a {
                        if !reads_dst {
                            joined[k].dst = step.dst;
                            fused_copy = true;
                        }
                        break;
                    }
                    if prev.dst == step.dst || reads_dst {
                        break;
                    }
                }
                if fused_copy {
                    continue;
                }
            }
            joined.push(step);
        }
        for step in &kept {
            each_read(step, &mut |r| uses[r as usize] = 0)
        }

        let mut i = 0;
        while i < joined.len() {
            if i + 1 < joined.len()
                && joined[i].op == FastOp::SinF
                && joined[i + 1].op == FastOp::CosF
                && joined[i].a == joined[i + 1].a
                && joined[i].dst != joined[i].a
                && joined[i].dst != joined[i + 1].dst
            {
                out.push(Fast {
                    op: FastOp::SinCosF,
                    dst: joined[i].dst,
                    a: joined[i].a,
                    b: joined[i + 1].dst,
                    c: 0,
                    d: 0,
                });
                i += 2;
                continue;
            }
            out.push(joined[i]);
            i += 1;
        }
        block.clear();
    }
}

fn returns_from_inside(body: &[Op], start: usize) -> bool {
    body.iter().enumerate().any(|(i, op)| {
        matches!(*op, Op::Branch { end, .. } | Op::Loop { end, .. }
            if body[i..end - start].iter().any(|op| matches!(op, Op::Result)))
    })
}

fn leaves(op: &Op) -> bool {
    matches!(op, Op::Result | Op::Exit | Op::Skip)
}

fn is_plain(code: &[Op], f: &Frame) -> bool {
    match &code[f.body.clone()] {
        [body @ .., Op::Result] => !body.iter().any(leaves),
        _ => false,
    }
}

impl Compiler<'_> {
    fn step(&mut self, op: FastOp, [dst, a, b, d]: [usize; 4]) -> usize {
        self.out.push(Fast { op, dst: dst as u16, a: a as u16, b: b as u16, c: 0, d: d as u16 });
        self.out.len() - 1
    }

    fn part(&mut self, range: Range<usize>) -> bool {
        let end = range.end;
        let is_whole = self.compile(range);
        self.flush(Edge::After(end));
        is_whole
    }

    fn enter(&mut self, function: usize) {
        let f = &self.frames[function];
        let end = f.result + f.width;
        let start = Edge::Start(function);
        let unset: Vec<_> = (f.clear..end).filter(|&r| self.lives.has(start, r)).collect();
        match f.zero {
            _ if unset.is_empty() => {}
            Some(zero) if unset.len() <= MOST_CLEARED => {
                self.block.extend(unset.into_iter().map(|r| lower_simple(&Op::Store(r, zero, 1), 0)))
            }
            _ => {
                self.flush(start);
                self.step(FastOp::Clear, [f.clear, end, 0, 0]);
            }
        }
    }

    fn compile(&mut self, range: Range<usize>) -> bool {
        let code = self.code;
        let mut pc = range.start;
        while pc < range.end {
            match code[pc] {
                Op::Exit | Op::Skip => return false,
                Op::Gate { cond, yes, skip } => {
                    self.flush(Edge::Before(pc));
                    let gate = self.step(FastOp::Gate, [0, cond, yes as usize, 0]);
                    if !self.part(pc + 1..pc + 1 + skip) {
                        return false;
                    }
                    self.out[gate].dst = self.out.len() as u16;
                    pc += 1 + skip;
                }
                Op::Loop { end, .. } if !code[pc + 1..end].iter().any(leaves) => {
                    self.flush(Edge::Before(pc));
                    let start = self.step(FastOp::Loop, [0, pc, 0, 0]);
                    if !self.part(pc + 1..end) {
                        return false;
                    }
                    self.out[start].dst = self.out.len() as u16;
                    pc = end;
                }
                Op::Call { function, dst }
                    if is_plain(code, &self.frames[function]) && self.out.len() < MOST_INLINED =>
                {
                    let f = &self.frames[function];
                    self.callers.push(pc);
                    self.enter(function);
                    let is_whole = self.compile(f.body.start..f.body.end - 1);
                    self.callers.pop();
                    if !is_whole {
                        return false;
                    }
                    self.block.extend((0..f.width).map(|k| lower_simple(&Op::Store(dst + k, f.result + k, 1), pc)));
                    pc += 1;
                }
                Op::Branch { end, .. } | Op::Loop { end, .. }
                    if matches!(code[pc], Op::Loop { .. }) || returns_from_inside(&code[pc + 1..end], pc + 1) =>
                {
                    self.flush(Edge::Before(pc));
                    self.step(FastOp::Fallback, [0, pc, end, 0]);
                    pc = end;
                }
                Op::Branch { cond, no, end } => {
                    self.flush(Edge::Before(pc));
                    let branch = self.step(FastOp::Branch, [end, cond, 0, pc]);
                    if !self.part(pc + 1..no) {
                        return false;
                    }
                    let jump = (no < end).then(|| self.step(FastOp::Jump, [0; 4]));
                    let other = self.out.len();
                    if !self.part(no..end) {
                        return false;
                    }
                    let after = self.out.len();
                    if after > u16::MAX as usize {
                        return false;
                    }
                    self.out[branch].b = other as u16;
                    self.out[branch].c = after as u16;
                    if let Some(jump) = jump {
                        self.out[jump].dst = after as u16;
                    }
                    pc = end;
                }
                Op::Result => {
                    let function = self.frames.partition_point(|f| f.body.end <= pc);
                    self.flush(Edge::Exit(function));
                    self.step(FastOp::Return, [0; 4]);
                    pc += 1;
                }
                ref op => {
                    self.block.push(lower_simple(op, pc));
                    pc += 1;
                }
            }
        }
        self.out.len() <= u16::MAX as usize
    }
}

pub(super) fn compile(code: &[Op], frames: &[Frame], registers: usize, is_entry: bool) -> Option<Arc<[Fast]>> {
    let body = frames.last()?.body.clone();
    if registers > u16::MAX as usize || code.len() > u16::MAX as usize || body.is_empty() {
        return None;
    }
    let mut compiler = Compiler {
        code,
        frames,
        lives: Lives::new(code, frames, registers, is_entry),
        aliases: Aliases::new(registers),
        needs: Needs::new(registers),
        uses: vec![0; registers],
        callers: Vec::new(),
        block: Vec::new(),
        out: Vec::new(),
    };
    if !compiler.part(body) {
        return None;
    }
    for step in &mut compiler.out {
        if step.op == FastOp::Fallback {
            match code[step.a as usize] {
                Op::Sample(..) => step.op = FastOp::Sample,
                Op::Eval(..) => step.op = FastOp::Eval,
                Op::Geometry(I::Dot, dst, [a, b, _], 3) => {
                    *step = Fast { op: FastOp::Dot3, dst: dst as u16, a: a as u16, b: b as u16, c: 0, d: 0 };
                }
                Op::Geometry(I::Length, dst, [a, _, _], 3) => {
                    *step = Fast { op: FastOp::Length3, dst: dst as u16, a: a as u16, b: 0, c: 0, d: 0 };
                }
                Op::Geometry(I::Distance, dst, [a, b, _], 3) => {
                    *step = Fast { op: FastOp::Distance3, dst: dst as u16, a: a as u16, b: b as u16, c: 0, d: 0 };
                }
                Op::Geometry(I::Normalize, dst, [a, _, _], 2) => {
                    *step = Fast { op: FastOp::Normalize2, dst: dst as u16, a: a as u16, b: 0, c: 0, d: 0 };
                }
                Op::Geometry(I::Normalize, dst, [a, _, _], 3) => {
                    *step = Fast { op: FastOp::Normalize3, dst: dst as u16, a: a as u16, b: 0, c: 0, d: 0 };
                }
                _ => {}
            }
        }
    }
    Some(compiler.out.into())
}

#[cold]
#[inline(never)]
fn run_fallback<const N: usize>(
    code: &[Op],
    range: Range<usize>,
    frames: &[Frame],
    r: &mut [Lanes<N>],
    flow: &mut Flow,
    sample: &mut Sampler<'_>,
) -> bool {
    let active = flow.active;
    let after = range.end;
    run(code, code, range, frames, r, flow, sample);
    if flow.active == active {
        return true;
    }
    if flow.active != 0 && after < code.len() {
        run(code, code, after..code.len(), frames, r, flow, sample);
    }
    false
}

#[cold]
#[inline(never)]
fn run_eval<const N: usize>(code: &[Op], pc: usize, r: &mut [Lanes<N>], active: u32) {
    if let Op::Eval(k, dst, args) = code[pc] {
        k.run(r, dst, args);
        if active != u32::MAX >> (32 - N) {
            k.masked(r, dst, args, active)
        }
    }
}

#[cold]
#[inline(never)]
fn run_select_masked<const N: usize>(r: &mut [Lanes<N>], dst: usize, a: usize, b: usize, c: usize, active: u32) {
    let (x, y, z) = (r[a], r[b], r[c]);
    let taken = flags(x) & active;
    r[dst] = if taken == 0 {
        z
    } else if taken == active {
        y
    } else {
        std::array::from_fn(|i| if x[i] != 0. { y[i] } else { z[i] })
    };
}

#[cold]
#[inline(never)]
fn run_ftoi_masked<const N: usize>(r: &mut [Lanes<N>], dst: usize, a: usize, active: u32) {
    let x = r[a];
    r[dst] = std::array::from_fn(|i| {
        if active & (1 << i) != 0 {
            f32::from_bits((if x[i] > 2147483520. { 2147483520 } else { x[i] as i32 }) as u32)
        } else {
            0.
        }
    });
}

#[inline(never)]
pub(super) fn run_fast<const N: usize>(
    fast: &[Fast],
    range: Range<usize>,
    code: &[Op],
    frames: &[Frame],
    r: &mut [Lanes<N>],
    flow: &mut Flow,
    sample: &mut Sampler<'_>,
) {
    let active = flow.active;
    let mut pc = range.start;
    while pc < range.end {
        let s = fast[pc];
        pc += 1;
        let dst = s.dst as usize;
        let a = s.a as usize;
        let b = s.b as usize;
        let c = s.c as usize;
        match s.op {
            FastOp::Copy1 => r[dst] = r[a],
            FastOp::Copy2 => {
                let v = [r[a], r[a + 1]];
                r[dst] = v[0];
                r[dst + 1] = v[1];
            }
            FastOp::Copy3 => {
                let v = [r[a], r[a + 1], r[a + 2]];
                r[dst] = v[0];
                r[dst + 1] = v[1];
                r[dst + 2] = v[2];
            }
            FastOp::Copy4 => {
                let v = [r[a], r[a + 1], r[a + 2], r[a + 3]];
                r[dst] = v[0];
                r[dst + 1] = v[1];
                r[dst + 2] = v[2];
                r[dst + 3] = v[3];
            }
            FastOp::AddF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| add_f(x[i], y[i]));
            }
            FastOp::SubF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| x[i] - y[i]);
            }
            FastOp::MulF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| mul_f(x[i], y[i]));
            }
            FastOp::DivF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| x[i] / y[i]);
            }
            FastOp::NegF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| -x[i]);
            }
            FastOp::MinF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| least(x[i], y[i]));
            }
            FastOp::MaxF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| most(x[i], y[i]));
            }
            FastOp::ClampF => {
                let (x, y, z) = (r[a], r[b], r[c]);
                r[dst] = std::array::from_fn(|i| clamp(x[i], y[i], z[i]));
            }
            FastOp::MixF => {
                let (x, y, z) = (r[a], r[b], r[c]);
                r[dst] = std::array::from_fn(|i| x[i] + (y[i] - x[i]) * z[i]);
            }
            FastOp::StepF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| if y[i] < x[i] { 0. } else { 1. });
            }
            FastOp::SmoothstepF => {
                let (x, y, z) = (r[a], r[b], r[c]);
                r[dst] = std::array::from_fn(|i| {
                    let t = clamp((z[i] - x[i]) / (y[i] - x[i]), 0., 1.);
                    t * t * (3. - 2. * t)
                });
            }
            FastOp::FmaF => {
                let (x, y, z) = (r[a], r[b], r[c]);
                r[dst] = std::array::from_fn(|i| x[i] * y[i] + z[i]);
            }
            FastOp::SinF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].sin());
            }
            FastOp::CosF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].cos());
            }
            FastOp::SinCosF => {
                let x = r[a];
                let mut sv = [0.0f32; N];
                let mut cv = [0.0f32; N];
                for i in 0..N {
                    let (sv_i, cv_i) = x[i].sin_cos();
                    sv[i] = sv_i;
                    cv[i] = cv_i;
                }
                r[dst] = sv;
                r[b] = cv;
            }
            FastOp::SqrtF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].sqrt());
            }
            FastOp::RsqrtF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| 1. / x[i].sqrt());
            }
            FastOp::AbsF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].abs());
            }
            FastOp::FloorF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| math::floor(x[i]));
            }
            FastOp::CeilF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].ceil());
            }
            FastOp::FractF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i] - math::floor(x[i]));
            }
            FastOp::SaturateF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| clamp(x[i], 0., 1.));
            }
            FastOp::SignF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| if x[i] > 0. { 1. } else if x[i] < 0. { -1. } else { 0. });
            }
            FastOp::ExpF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].exp());
            }
            FastOp::LogF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| x[i].ln());
            }
            FastOp::PowF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| x[i].powf(y[i]));
            }
            FastOp::FmodF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| x[i] - y[i] * (x[i] / y[i]).trunc());
            }
            FastOp::ModF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| x[i] - y[i] * math::floor(x[i] / y[i]));
            }
            FastOp::Select => {
                if active != u32::MAX >> (32 - N) {
                    run_select_masked(r, dst, a, b, c, active);
                } else {
                    let (x, y, z) = (r[a], r[b], r[c]);
                    r[dst] = std::array::from_fn(|i| if x[i] != 0. { y[i] } else { z[i] });
                }
            }
            FastOp::LtF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| if x[i] < y[i] { 1. } else { 0. });
            }
            FastOp::LeF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| if x[i] <= y[i] { 1. } else { 0. });
            }
            FastOp::GtF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| if x[i] > y[i] { 1. } else { 0. });
            }
            FastOp::GeF => {
                let (x, y) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| if x[i] >= y[i] { 1. } else { 0. });
            }
            FastOp::AddI => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].wrapping_add(y[i])));
            }
            FastOp::SubI => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].wrapping_sub(y[i])));
            }
            FastOp::MulI => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].wrapping_mul(y[i])));
            }
            FastOp::BitAnd => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i] & y[i]));
            }
            FastOp::BitOr => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i] | y[i]));
            }
            FastOp::BitXor => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i] ^ y[i]));
            }
            FastOp::Shl => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].wrapping_shl(y[i])));
            }
            FastOp::ShrI => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits((x[i] as i32).wrapping_shr(y[i]) as u32));
            }
            FastOp::DivU => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].checked_div(y[i]).unwrap_or(x[i])));
            }
            FastOp::RemU => {
                let (x, y) = (r[a].map(f32::to_bits), r[b].map(f32::to_bits));
                r[dst] = std::array::from_fn(|i| f32::from_bits(x[i].checked_rem(y[i]).unwrap_or(0)));
            }
            FastOp::FToI => {
                if active != u32::MAX >> (32 - N) {
                    run_ftoi_masked(r, dst, a, active);
                } else {
                    let x = r[a];
                    r[dst] = std::array::from_fn(|i| {
                        f32::from_bits((if x[i] > 2147483520. { 2147483520 } else { x[i] as i32 }) as u32)
                    });
                }
            }
            FastOp::IToF => {
                let x = r[a];
                r[dst] = std::array::from_fn(|i| (x[i].to_bits() as i32) as f32);
            }
            FastOp::Dot3 => {
                let (ax, ay, az) = (r[a], r[a + 1], r[a + 2]);
                let (bx, by, bz) = (r[b], r[b + 1], r[b + 2]);
                r[dst] = std::array::from_fn(|i| ((0. + ax[i] * bx[i]) + ay[i] * by[i]) + az[i] * bz[i]);
            }
            FastOp::Length3 => {
                let (ax, ay, az) = (r[a], r[a + 1], r[a + 2]);
                r[dst] = std::array::from_fn(|i| (((0. + ax[i] * ax[i]) + ay[i] * ay[i]) + az[i] * az[i]).sqrt());
            }
            FastOp::Distance3 => {
                let (ax, ay, az) = (r[a], r[a + 1], r[a + 2]);
                let (bx, by, bz) = (r[b], r[b + 1], r[b + 2]);
                r[dst] = std::array::from_fn(|i| {
                    let dx = ax[i] - bx[i];
                    let dy = ay[i] - by[i];
                    let dz = az[i] - bz[i];
                    (((0. + dx * dx) + dy * dy) + dz * dz).sqrt()
                });
            }
            FastOp::Normalize2 => {
                let (ax, ay) = (r[a], r[a + 1]);
                let inv: Lanes<N> = std::array::from_fn(|i| 1. / ((0. + ax[i] * ax[i]) + ay[i] * ay[i]).sqrt());
                r[dst] = std::array::from_fn(|i| ax[i] * inv[i]);
                r[dst + 1] = std::array::from_fn(|i| ay[i] * inv[i]);
            }
            FastOp::Normalize3 => {
                let (ax, ay, az) = (r[a], r[a + 1], r[a + 2]);
                let inv: Lanes<N> = std::array::from_fn(|i| {
                    1. / (((0. + ax[i] * ax[i]) + ay[i] * ay[i]) + az[i] * az[i]).sqrt()
                });
                r[dst] = std::array::from_fn(|i| ax[i] * inv[i]);
                r[dst + 1] = std::array::from_fn(|i| ay[i] * inv[i]);
                r[dst + 2] = std::array::from_fn(|i| az[i] * inv[i]);
            }
            FastOp::Dot2 => {
                let (ax, ay, bx, by) = (r[a], r[b], r[c], r[s.d as usize]);
                r[dst] = std::array::from_fn(|i| (0. + ax[i] * bx[i]) + ay[i] * by[i]);
            }
            FastOp::Length2 => {
                let (ax, ay) = (r[a], r[b]);
                r[dst] = std::array::from_fn(|i| ((0. + ax[i] * ax[i]) + ay[i] * ay[i]).sqrt());
            }
            FastOp::Distance2 => {
                let (ax, ay, bx, by) = (r[a], r[b], r[c], r[s.d as usize]);
                r[dst] = std::array::from_fn(|i| {
                    let dx = ax[i] - bx[i];
                    let dy = ay[i] - by[i];
                    ((0. + dx * dx) + dy * dy).sqrt()
                });
            }
            FastOp::Branch => {
                let bits = flags(r[a]) & active;
                if bits == 0 {
                    pc = b;
                } else if bits != active {
                    if !run_fallback(code, (s.d as usize)..dst, frames, r, flow, sample) {
                        return;
                    }
                    pc = c;
                }
            }
            FastOp::Jump => pc = dst,
            FastOp::Gate => {
                let taken = active & flags(r[a]);
                if if b != 0 { taken == 0 } else { taken == active } {
                    pc = dst
                }
            }
            FastOp::Loop => {
                if let Op::Loop { at, start, count, step, .. } = code[a] {
                    for k in 0..count {
                        let value = start.wrapping_add((k as i32).wrapping_mul(step));
                        r[at] = [f32::from_bits(value as u32); N];
                        run_fast(fast, pc..dst, code, frames, r, flow, sample);
                    }
                }
                pc = dst
            }
            FastOp::Clear => r[dst..a].fill([0.; N]),
            FastOp::Eval => run_eval(code, a, r, active),
            FastOp::Fallback => {
                if !run_fallback(code, a..b, frames, r, flow, sample) {
                    return;
                }
            }
            FastOp::Sample => {
                if let Op::Sample(tex, dst, uv, lod) = code[a] {
                    read_texture(r, (tex, dst, uv, lod), active, sample)
                }
            }
            FastOp::Return => return,
        }
    }
}
