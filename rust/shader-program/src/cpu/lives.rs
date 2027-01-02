use super::*;

const WIDEST: usize = 16;

impl Kernel {
    pub fn arity(self) -> usize {
        match self {
            Self::Copy | Self::RemainderMask(_) | Self::Unary(..) | Self::Convert(..) | Self::Slope(_) => 1,
            Self::Binary(..) => 2,
            Self::Select => 3,
            Self::Intrinsic(k, _) => k.arity(),
        }
    }
}

impl Op {
    pub fn reads(&self, frames: &[Frame]) -> impl Iterator<Item = Range<usize>> {
        let one = |at: usize| at..at + 1;
        let wide = |at: usize| at..at + WIDEST;
        let mut fixed = [const { 0..0 }; 3];
        let mut steps: &[Index] = &[];
        match self {
            Self::Eval(kernel, _, args) => {
                for (range, &arg) in fixed.iter_mut().zip(&args[..kernel.arity()]) {
                    *range = one(arg)
                }
            }
            Self::Geometry(k, _, args, _) => {
                for (range, &arg) in fixed.iter_mut().zip(&args[..k.arity()]) {
                    *range = wide(arg)
                }
            }
            Self::Product { a, b, .. } => fixed = [wide(*a), wide(*b), 0..0],
            Self::Gather { base, index, .. } => {
                fixed = [*base..base + (index.last + 1) * index.width, one(index.at), 0..0]
            }
            Self::Sample(_, _, uv, lod) => fixed = [*uv..uv + 2, lod.map_or(0..0, one), 0..0],
            Self::Store(_, src, n) => fixed[0] = *src..src + n,
            Self::Scatter(s) => {
                fixed[0] = wide(s.src);
                steps = &s.steps
            }
            Self::Branch { cond, .. } | Self::Gate { cond, .. } => fixed[0] = one(*cond),
            Self::Call { function, .. } => fixed[0] = frames[*function].first..frames[*function].clear,
            Self::Loop { .. } | Self::Result | Self::Exit | Self::Skip => {}
        }
        fixed.into_iter().chain(steps.iter().map(move |step| one(step.at)))
    }

    pub fn writes(&self) -> Option<Range<usize>> {
        match *self {
            Self::Eval(_, dst, _) => Some(dst..dst + 1),
            Self::Geometry(_, dst, ..) | Self::Product { dst, .. } => Some(dst..dst + WIDEST),
            Self::Gather { dst, index, .. } => Some(dst..dst + index.width),
            Self::Sample(_, dst, ..) => Some(dst..dst + 4),
            Self::Store(dst, _, n) => Some(dst..dst + n),
            _ => None,
        }
    }
}

type Set = Vec<u64>;

fn add(set: &mut [u64], registers: Range<usize>) {
    let end = registers.end.min(set.len() * 64);
    if registers.start >= end {
        return;
    }
    let first = registers.start / 64;
    let last = (end - 1) / 64;
    let lo_mask = u64::MAX << (registers.start % 64);
    let hi_mask = u64::MAX >> (63 - (end - 1) % 64);
    if first == last {
        set[first] |= lo_mask & hi_mask;
    } else {
        set[first] |= lo_mask;
        set[first + 1..last].fill(u64::MAX);
        set[last] |= hi_mask;
    }
}

fn remove(set: &mut [u64], registers: Range<usize>) {
    if registers.start >= registers.end {
        return;
    }
    let first = registers.start / 64;
    let last = (registers.end - 1) / 64;
    let lo_mask = u64::MAX << (registers.start % 64);
    let hi_mask = u64::MAX >> (63 - (registers.end - 1) % 64);
    if first == last {
        set[first] &= !(lo_mask & hi_mask);
    } else {
        set[first] &= !lo_mask;
        set[first + 1..last].fill(0);
        set[last] &= !hi_mask;
    }
}

fn join_within(buf: &mut [u64], dst: usize, src: usize, words: usize) -> bool {
    let mut has_more = false;
    for k in 0..words {
        let more = buf[src + k];
        let word = &mut buf[dst + k];
        has_more |= more & !*word != 0;
        *word |= more;
    }
    has_more
}

fn edge_place(edge: Edge) -> (usize, usize) {
    match edge {
        Edge::Before(pc) => (0, pc),
        Edge::After(pc) => (1, pc),
        Edge::Called(pc) => (2, pc),
        Edge::Start(function) => (3, function),
        Edge::Exit(function) => (4, function),
    }
}

fn save_edge(places: &mut [Vec<u32>; 5], sets: &mut Vec<u64>, words: usize, edge: Edge, live: &[u64]) {
    let (kind, i) = edge_place(edge);
    let at = &mut places[kind][i];
    if *at == 0 {
        *at = (sets.len() / words) as u32;
        sets.extend_from_slice(live);
    } else {
        let start = *at as usize * words;
        join(&mut sets[start..start + words], live);
    }
}

fn join(set: &mut [u64], other: &[u64]) -> bool {
    let mut has_more = false;
    for (word, &more) in set.iter_mut().zip(other) {
        has_more |= more & !*word != 0;
        *word |= more
    }
    has_more
}

#[derive(Clone, Copy)]
pub(super) enum Edge {
    Before(usize),
    After(usize),
    Called(usize),
    Start(usize),
    Exit(usize),
}

pub(super) struct Lives<'a> {
    code: &'a [Op],
    frames: &'a [Frame],
    words: usize,
    sets: Vec<u64>,
    places: [Vec<u32>; 5],
    loops: Vec<usize>,
    starts: Vec<usize>,
    scratch: Vec<u64>,
    exit: Set,
    called: Vec<bool>,
}

impl<'a> Lives<'a> {
    pub fn new(code: &'a [Op], frames: &'a [Frame], registers: usize, is_entry: bool) -> Self {
        let words = registers.div_ceil(64);
        let mut lives = Self {
            code,
            frames,
            words,
            sets: vec![0; words],
            places: [code.len() + 1, code.len() + 1, code.len(), frames.len(), frames.len()].map(|n| vec![0; n]),
            loops: Vec::new(),
            starts: Vec::new(),
            scratch: Vec::with_capacity(words * 4),
            exit: vec![0; words],
            called: vec![false; frames.len()],
        };
        for (i, f) in frames.iter().enumerate().rev() {
            let is_last = i + 1 == frames.len();
            if !is_last && !lives.called[i] {
                continue;
            }
            lives.exit.fill(0);
            add(&mut lives.exit, f.result..f.result + f.width);
            loop {
                lives.scratch.clear();
                lives.scratch.extend_from_slice(&lives.exit);
                lives.trace(f.body.clone(), 0);
                save_edge(&mut lives.places, &mut lives.sets, lives.words, Edge::Start(i), &lives.scratch[..words]);
                if !(is_last && is_entry) || !join(&mut lives.exit, &lives.scratch[..words]) {
                    break;
                }
            }
            save_edge(&mut lives.places, &mut lives.sets, lives.words, Edge::Exit(i), &lives.exit);
        }
        lives
    }

    pub fn has(&self, edge: Edge, register: usize) -> bool {
        let (kind, i) = edge_place(edge);
        match self.places[kind][i] as usize {
            0 => true,
            at => self.sets[at * self.words + register / 64] >> (register % 64) & 1 != 0,
        }
    }

    fn push_copy(&mut self, src_at: usize) -> usize {
        let at = self.scratch.len();
        self.scratch.extend_from_within(src_at..src_at + self.words);
        at
    }

    fn trace(&mut self, range: Range<usize>, live_at: usize) {
        let words = self.words;
        save_edge(&mut self.places, &mut self.sets, words, Edge::After(range.end), &self.scratch[live_at..live_at + words]);
        let starts_mark = self.starts.len();
        let mut pc = range.start;
        while pc < range.end {
            self.starts.push(pc);
            pc = match self.code[pc] {
                Op::Branch { end, .. } | Op::Loop { end, .. } => end,
                Op::Gate { skip, .. } => pc + 1 + skip,
                _ => pc + 1,
            };
        }
        let starts_end = self.starts.len();
        for idx in (starts_mark..starts_end).rev() {
            let pc = self.starts[idx];
            let op = &self.code[pc];
            match *op {
                Op::Branch { no, end, .. } => {
                    let other_at = self.push_copy(live_at);
                    self.trace(no..end, other_at);
                    self.trace(pc + 1..no, live_at);
                    join_within(&mut self.scratch, live_at, other_at, words);
                    self.scratch.truncate(other_at);
                }
                Op::Gate { skip, .. } => {
                    let inner_at = self.push_copy(live_at);
                    self.trace(pc + 1..pc + 1 + skip, inner_at);
                    join_within(&mut self.scratch, live_at, inner_at, words);
                    self.scratch.truncate(inner_at);
                }
                Op::Loop { at, end, .. } => loop {
                    let after_at = self.push_copy(live_at);
                    self.loops.push(after_at);
                    let inner_at = self.push_copy(live_at);
                    self.trace(pc + 1..end, inner_at);
                    self.loops.pop();
                    remove(&mut self.scratch[inner_at..inner_at + words], at..at + 1);
                    let changed = join_within(&mut self.scratch, live_at, inner_at, words);
                    self.scratch.truncate(after_at);
                    if !changed {
                        break;
                    }
                },
                Op::Exit | Op::Skip => {
                    if let Some(&after_at) = self.loops.last() {
                        self.scratch.copy_within(after_at..after_at + words, live_at);
                    }
                }
                Op::Result => self.scratch[live_at..live_at + words].copy_from_slice(&self.exit),
                Op::Eval(_, dst, _) => remove(&mut self.scratch[live_at..live_at + words], dst..dst + 1),
                Op::Store(dst, _, n) => remove(&mut self.scratch[live_at..live_at + words], dst..dst + n),
                Op::Call { function, dst } => {
                    self.called[function] = true;
                    save_edge(&mut self.places, &mut self.sets, words, Edge::Called(pc), &self.scratch[live_at..live_at + words]);
                    remove(&mut self.scratch[live_at..live_at + words], dst..dst + self.frames[function].width);
                }
                _ => {}
            }
            op.reads(self.frames).for_each(|range| add(&mut self.scratch[live_at..live_at + words], range));
            if matches!(op, Op::Branch { .. } | Op::Gate { .. } | Op::Loop { .. }) {
                save_edge(&mut self.places, &mut self.sets, words, Edge::Before(pc), &self.scratch[live_at..live_at + words]);
            }
        }
        self.starts.truncate(starts_mark);
    }
}
