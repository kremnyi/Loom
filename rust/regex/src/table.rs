use crate::class::{Class, before, decode, is_word};
use crate::pattern::Assertion;
use crate::search::{Place, Search, Step};

const ENOUGH_TEXT: usize = 2048;
const MOST_STATES: usize = 128;
const MOST_SETS: usize = 3;
const LANES: usize = 4;

const UNKNOWN: u16 = 0;
const FOUND: u16 = 1;
const LOST: u16 = 2;
const FIRST: u16 = 3;

type Outcome<T> = Result<T, Option<bool>>;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Edge,
    Other,
    Word,
}

struct Table {
    symbols: [u8; 256],
    samples: Vec<u8>,
    sets: Vec<Class>,
    width: usize,
    stride_shift: u32,
    steps: Vec<Place>,
    step_indices: Vec<u8>,
    states: Vec<(u128, Side)>,
    next: Vec<u16>,
    self_loops: Vec<[u64; 2]>,
    stack: Vec<Place>,
    seen: Vec<u32>,
    stamp: u32,
}

#[derive(Default)]
pub(crate) struct Reader {
    read: usize,
    is_off: bool,
    table: Option<Box<Table>>,
}

impl Reader {
    pub(crate) fn matches(&mut self, search: &Search, text: &[u8]) -> Option<bool> {
        self.read = self.read.saturating_add(text.len());
        if self.is_off || self.read < ENOUGH_TEXT {
            return None;
        }
        let table = self.table.get_or_insert_with(|| Box::new(Table::new(search)));
        match table.matches(search, text) {
            Ok(found) | Err(Some(found)) => Some(found),
            Err(None) => {
                (self.is_off, self.table) = (true, None);
                None
            }
        }
    }
}

impl Table {
    fn new(search: &Search) -> Table {
        let mut table = Table {
            symbols: [0; 256],
            samples: Vec::new(),
            sets: search.classes.iter().filter(|class| class.has_set()).cloned().collect(),
            width: 0,
            stride_shift: 0,
            steps: (0..search.steps.len() as Place)
                .filter(|&place| matches!(search.steps[usize::from(place)], Step::Class(..) | Step::Run(..)))
                .collect(),
            step_indices: Vec::new(),
            states: Vec::new(),
            next: Vec::new(),
            self_loops: Vec::new(),
            stack: Vec::new(),
            seen: Vec::new(),
            stamp: 0,
        };
        if table.sets.len() > MOST_SETS || table.steps.len() > u128::BITS as usize {
            return table;
        }
        table.step_indices = vec![u8::MAX; search.steps.len()];
        for (index, &place) in table.steps.iter().enumerate() {
            table.step_indices[usize::from(place)] = index as u8;
        }
        table.seen = vec![0; search.steps.len()];
        table.next.resize(usize::from(FIRST), UNKNOWN);
        let sig_len = search.classes.len() + usize::from(search.has_boundary);
        let mut count = 0usize;
        if sig_len <= u128::BITS as usize {
            let mut sigs = [0u128; 128];
            for (bit, class) in search.classes.iter().enumerate() {
                let mask = 1u128 << bit;
                for byte in 0..128u8 {
                    if class.has(byte) {
                        sigs[usize::from(byte)] |= mask;
                    }
                }
            }
            if search.has_boundary {
                let mask = 1u128 << search.classes.len();
                for byte in 0..128u8 {
                    if is_word(byte) {
                        sigs[usize::from(byte)] |= mask;
                    }
                }
            }
            let mut unique = [0u128; 128];
            for byte in 0..128u8 {
                let sig = sigs[usize::from(byte)];
                let index = unique[..count].iter().position(|&other| other == sig).unwrap_or(count);
                if index == count {
                    unique[count] = sig;
                    table.samples.push(byte);
                    count += 1;
                }
                table.symbols[usize::from(byte)] = index as u8;
            }
        } else {
            let sig_len = search.classes.len() + 1;
            let mut kinds: Vec<bool> = Vec::new();
            let mut kind: Vec<bool> = Vec::with_capacity(sig_len);
            for byte in 0..128u8 {
                let is_word = search.has_boundary && is_word(byte);
                kind.clear();
                kind.extend(search.classes.iter().map(|class| class.has(byte)));
                kind.push(is_word);
                let index = kinds
                    .chunks_exact(sig_len)
                    .position(|other| other == kind.as_slice())
                    .unwrap_or(count);
                if index == count {
                    kinds.extend_from_slice(&kind);
                    table.samples.push(byte);
                    count += 1;
                }
                table.symbols[usize::from(byte)] = index as u8;
            }
        }
        table.symbols[128..192].fill(count as u8 + 1);
        table.symbols[192..].fill(count as u8);
        table.width = count + 2.max(1 << table.sets.len().min(MOST_SETS)) + 1;
        table.stride_shift = table.width.next_power_of_two().trailing_zeros();
        table
    }

    fn matches(&mut self, search: &Search, text: &[u8]) -> Outcome<bool> {
        if self.sets.len() > MOST_SETS || self.steps.len() > u128::BITS as usize {
            return Err(None);
        }
        let mut state = self.state((0, Side::Edge))?;
        if !self.sets.is_empty() {
            state = self.run_sets(search, text, state)?;
        } else if text.len() < 256 || search.anchored {
            state = self.run(search, text, state)?;
        } else {
            state = self.run_lanes(search, text, state)?;
        }
        self.step(search, state, self.width - 1).map(|_| false)
    }

    fn step(&mut self, search: &Search, state: u16, symbol: usize) -> Outcome<u16> {
        let mut next = self.next[usize::from(state) + symbol];
        if next == UNKNOWN {
            next = self.fill(search, state, symbol)?;
        }
        if next < FIRST { Err(Some(next == FOUND)) } else { Ok(next) }
    }

    fn run(&mut self, search: &Search, text: &[u8], mut state: u16) -> Outcome<u16> {
        let mut at = 0;
        let shift = self.stride_shift;
        while at < text.len() {
            let mut cur = usize::from(state);
            let mut mask = self.self_loops[(cur - usize::from(FIRST)) >> shift];
            let symbols = &self.symbols;
            let table = &self.next;
            let self_loops = &self.self_loops;
            while at < text.len() {
                let byte = text[at];
                if byte < 128 && (mask[usize::from(byte >> 6)] >> (byte & 63)) & 1 != 0 {
                    at += 1;
                    continue;
                }
                let symbol = usize::from(symbols[usize::from(byte)]);
                let next = table[cur + symbol];
                if next < FIRST {
                    break;
                }
                let next_usize = usize::from(next);
                if next_usize != cur {
                    cur = next_usize;
                    mask = self_loops[(cur - usize::from(FIRST)) >> shift];
                }
                at += 1;
            }
            if at < text.len() {
                let symbol = usize::from(self.symbols[usize::from(text[at])]);
                state = self.step(search, cur as u16, symbol)?;
                at += 1;
            } else {
                state = cur as u16;
            }
        }
        Ok(state)
    }

    fn run_sets(&mut self, search: &Search, text: &[u8], mut state: u16) -> Outcome<u16> {
        let mut at = 0;
        while at < text.len() {
            let mut cur = usize::from(state);
            let symbols = &self.symbols;
            let table = &self.next;
            while at < text.len() {
                let byte = text[at];
                if byte >= 128 {
                    break;
                }
                let next = table[cur + usize::from(symbols[usize::from(byte)])];
                if next < FIRST {
                    break;
                }
                cur = usize::from(next);
                at += 1;
            }
            if at >= text.len() {
                state = cur as u16;
                break;
            }
            let mut symbol = usize::from(self.symbols[usize::from(text[at])]);
            if text[at] < 128 {
                at += 1;
            } else {
                let (scalar, end) = decode(text, at);
                at = end;
                for (bit, set) in self.sets.iter().enumerate() {
                    symbol += usize::from(set.accepts_wide(scalar)) << bit;
                }
            }
            state = self.step(search, cur as u16, symbol)?;
        }
        Ok(state)
    }

    fn run_lanes(&mut self, search: &Search, text: &[u8], state: u16) -> Outcome<u16> {
        let mut first = [state; LANES];
        let from: [usize; LANES] =
            std::array::from_fn(|lane| if lane == 0 { 0 } else { before(text, lane * text.len() / LANES) });
        for lane in 1..LANES {
            let side = if search.has_boundary && is_word(text[from[lane] - 1]) { Side::Word } else { Side::Other };
            first[lane] = self.state((0, side))?;
        }
        let length = (0..LANES).map(|lane| from.get(lane + 1).unwrap_or(&text.len()) - from[lane]).min().unwrap_or(0);
        let p0 = &text[from[0]..from[0] + length];
        let p1 = &text[from[1]..from[1] + length];
        let p2 = &text[from[2]..from[2] + length];
        let p3 = &text[from[3]..from[3] + length];
        let mut last = first;
        let parts = [p0, p1, p2, p3];
        for index in 0..length {
            let entries: [usize; LANES] = std::array::from_fn(|lane| {
                usize::from(last[lane]) + usize::from(self.symbols[usize::from(parts[lane][index])])
            });
            let next = entries.map(|entry| self.next[entry]);
            if next.iter().fold(false, |any, &next| any | (next < FIRST)) {
                for lane in 0..LANES {
                    last[lane] = self.step(search, last[lane], entries[lane] - usize::from(last[lane]))?;
                }
            } else {
                last = next;
            }
        }
        let mut state = last[0];
        for lane in 1..LANES {
            state = self.run(search, &text[from[lane - 1] + length..from[lane]], state)?;
            let (mut fresh, mut bytes) = (first[lane], parts[lane].iter());
            while state != fresh
                && let Some(&byte) = bytes.next()
            {
                let symbol = usize::from(self.symbols[usize::from(byte)]);
                state = self.step(search, state, symbol)?;
                fresh = self.step(search, fresh, symbol)?;
            }
            if state == fresh {
                state = last[lane];
            }
        }
        self.run(search, &text[from[LANES - 1] + length..], state)
    }

    fn state(&mut self, state: (u128, Side)) -> Outcome<u16> {
        let index = self.states.iter().position(|other| *other == state).unwrap_or(self.states.len());
        if index == self.states.len() {
            if index == MOST_STATES {
                return Err(None);
            }
            self.states.push(state);
            self.next.resize(self.next.len() + (1usize << self.stride_shift), UNKNOWN);
            self.self_loops.push([0; 2]);
        }
        Ok((usize::from(FIRST) + (index << self.stride_shift)) as u16)
    }

    fn accepts(&self, class: &Class, symbol: usize) -> bool {
        let wide = self.samples.len();
        match self.samples.get(symbol) {
            Some(&byte) => class.has(byte),
            None if symbol == self.width - 1 => false,
            None => match self.sets.iter().position(|set| set == class) {
                Some(bit) => (symbol - wide) >> bit & 1 != 0,
                None => class.is_wide(),
            },
        }
    }

    fn fill(&mut self, search: &Search, state: u16, symbol: usize) -> Outcome<u16> {
        let state_index = usize::from(state - FIRST) >> self.stride_shift;
        let (used, left) = self.states[state_index];
        let right = match self.samples.get(symbol) {
            None if symbol == self.width - 1 => Side::Edge,
            Some(&byte) if search.has_boundary && is_word(byte) => Side::Word,
            _ => Side::Other,
        };
        let next = if self.sets.is_empty() && symbol == self.samples.len() + 1 {
            state
        } else {
            match self.reach(search, used, (left, right), symbol) {
                None => FOUND,
                Some(0) if search.anchored => LOST,
                Some(_) if right == Side::Edge => LOST,
                Some(used) => self.state((used, right))?,
            }
        };
        self.next[usize::from(state) + symbol] = next;
        if next == state && symbol < self.samples.len() {
            let sym = symbol as u8;
            let mask = &mut self.self_loops[state_index];
            for byte in 0..128u8 {
                if self.symbols[usize::from(byte)] == sym {
                    mask[usize::from(byte >> 6)] |= 1u64 << (byte & 63);
                }
            }
        }
        Ok(next)
    }

    fn reach(&mut self, search: &Search, used: u128, (left, right): (Side, Side), symbol: usize) -> Option<u128> {
        self.stack.clear();
        if !search.anchored || left == Side::Edge {
            self.stack.push(search.start);
        }
        let mut bits = used;
        while bits != 0 {
            let index = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let place = self.steps[index];
            self.stack.push(if let Step::Class(_, next) = search.steps[usize::from(place)] { next } else { place });
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let stamp = self.stamp;
        let mut reached = 0;
        while let Some(place) = self.stack.pop() {
            let seen_slot = &mut self.seen[usize::from(place)];
            if *seen_slot == stamp {
                continue;
            }
            *seen_slot = stamp;
            let class = match search.steps[usize::from(place)] {
                Step::Accept => return None,
                Step::Save(_, next) => {
                    self.stack.push(next);
                    continue;
                }
                Step::Split(_, a, b) => {
                    self.stack.extend([a, b]);
                    continue;
                }
                Step::Assert(test, next) => {
                    let holds = match test {
                        Assertion::Start => left == Side::Edge,
                        Assertion::End => right == Side::Edge,
                        Assertion::Boundary => (left == Side::Word) != (right == Side::Word),
                        Assertion::Interior => (left == Side::Word) == (right == Side::Word),
                    };
                    if holds {
                        self.stack.push(next);
                    }
                    continue;
                }
                Step::Class(class, _) => class,
                Step::Run(_, class, next, _) => {
                    self.stack.push(next);
                    class
                }
            };
            if self.accepts(&search.classes[usize::from(class)], symbol) {
                let index = self.step_indices[usize::from(place)];
                if index != u8::MAX {
                    reached |= 1 << index;
                }
            }
        }
        Some(reached)
    }
}
