const LONGEST: usize = 15;
const ROOT: usize = 8;
const CODE_LEN_BITS: usize = 7;
const GOES_ON: u32 = 0x80;
const MAX_SYMBOLS: usize = 2328;
const LENGTHS: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

#[derive(Clone, Copy)]
pub(super) struct Bits<'a> {
    data: &'a [u8],
    value: u64,
    count: u32,
    missing: usize,
}

impl<'a> Bits<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            value: 0,
            count: 0,
            missing: 0,
        }
    }

    pub(super) fn all_there(&self) -> Option<()> {
        (self.count as usize >= self.missing).then_some(())
    }

    #[inline(always)]
    pub(super) fn fill(&mut self) -> Option<()> {
        let Some(next) = self.data.first_chunk() else {
            self.fill_from_the_end();
            return self.all_there();
        };
        self.value |= u64::from_le_bytes(*next) << (self.count & 63);
        self.data = &self.data[((63 - self.count) / 8) as usize..];
        self.count |= 56;
        Some(())
    }

    #[cold]
    fn fill_from_the_end(&mut self) {
        while self.count < 56 {
            if let Some((next, rest)) = self.data.split_first() {
                self.value |= u64::from(*next) << self.count;
                self.data = rest;
            } else {
                self.missing += 8;
            }
            self.count += 8;
        }
    }

    #[inline(always)]
    fn skip(&mut self, count: u32) {
        self.value >>= count & 63;
        self.count -= count;
    }

    #[inline(always)]
    pub(super) fn number(&mut self, count: u32) -> u32 {
        self.fill_below(count);
        let number = self.value as u32 & ((1 << count) - 1);
        self.skip(count);
        number
    }

    #[inline(always)]
    pub(super) fn fill_below(&mut self, count: u32) {
        if self.count < count {
            self.fill();
        }
    }

    pub(super) fn flag(&mut self) -> bool {
        self.number(1) == 1
    }

    #[inline(always)]
    pub(super) fn amount(&mut self, prefix: u32) -> usize {
        if prefix < 4 {
            return prefix as usize + 1;
        }
        let more = (prefix - 2) >> 1;
        ((2 + (prefix & 1)) << more) as usize + self.number(more) as usize + 1
    }
}

struct SmallCode {
    table: [u16; 1 << CODE_LEN_BITS],
}

impl SmallCode {
    fn new(lengths: &[u8; 19]) -> Option<Self> {
        let mut counts = [0_usize; CODE_LEN_BITS + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        if counts[0] + 1 == 19 {
            let only = lengths.iter().position(|&length| length > 0)? as u16;
            return Some(Self {
                table: [only << 4; 1 << CODE_LEN_BITS],
            });
        }
        counts[0] = 0;
        let used: usize = (1..=CODE_LEN_BITS)
            .map(|length| counts[length] << (CODE_LEN_BITS - length))
            .sum();
        if used != 1 << CODE_LEN_BITS {
            return None;
        }
        let mut places = [0_usize; CODE_LEN_BITS + 1];
        for length in 1..CODE_LEN_BITS {
            places[length + 1] = places[length] + counts[length];
        }
        let mut sorted = [0_u8; 19];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                let place = &mut places[usize::from(length)];
                sorted[*place] = symbol as u8;
                *place += 1;
            }
        }
        let mut table = [0_u16; 1 << CODE_LEN_BITS];
        let mut at = 0;
        let mut key = 0;
        for length in 1..=CODE_LEN_BITS {
            let step = 1 << length;
            for _ in 0..counts[length] {
                let entry = u16::from(sorted[at]) << 4 | length as u16;
                at += 1;
                if length == CODE_LEN_BITS {
                    table[key] = entry;
                } else {
                    for slot in table[key..].iter_mut().step_by(step) {
                        *slot = entry;
                    }
                }
                key = next(key, length);
            }
        }
        Some(Self { table })
    }

    #[inline(always)]
    fn symbol(&self, bits: &mut Bits) -> u8 {
        let entry = self.table[bits.value as usize & ((1 << CODE_LEN_BITS) - 1)];
        bits.skip(u32::from(entry & 15));
        (entry >> 4) as u8
    }
}

pub(super) struct Code {
    root: [u32; 1 << ROOT],
    more: Vec<u32>,
    only: Option<u32>,
}

impl Code {
    pub(super) fn read(bits: &mut Bits, symbols: usize) -> Option<Self> {
        if bits.flag() {
            let is_pair = bits.flag();
            let width = if bits.flag() { 8 } else { 1 };
            let first = bits.number(width);
            let second = if is_pair { bits.number(8) } else { first };
            let is_known = (first.max(second) as usize) < symbols;
            return is_known.then(|| Self::pair(first.min(second), first.max(second), is_pair));
        }
        let mut code_lengths = [0u8; 19];
        let count = 4 + bits.number(4) as usize;
        for &place in &LENGTHS[..count] {
            code_lengths[place] = bits.number(3) as u8;
        }
        let code = SmallCode::new(&code_lengths)?;
        let mut left = symbols;
        if bits.flag() {
            let width = 2 + 2 * bits.number(3);
            left = 2 + bits.number(width) as usize;
            if left > symbols {
                return None;
            }
        }
        if symbols <= 280 {
            let mut lengths = [0u8; 280];
            Self::read_lengths(bits, &code, &mut lengths[..symbols], left)
        } else if symbols <= 536 {
            let mut lengths = [0u8; 536];
            Self::read_lengths(bits, &code, &mut lengths[..symbols], left)
        } else {
            let mut lengths = [0u8; MAX_SYMBOLS];
            Self::read_lengths(bits, &code, &mut lengths[..symbols], left)
        }
    }

    fn read_lengths(
        bits: &mut Bits,
        code: &SmallCode,
        lengths: &mut [u8],
        mut left: usize,
    ) -> Option<Self> {
        let symbols = lengths.len();
        let (mut at, mut last) = (0, 8u8);
        while at < symbols && left > 0 {
            left -= 1;
            if bits.count < 15 {
                bits.fill()?;
            }
            let length = code.symbol(bits);
            if length < 16 {
                lengths[at] = length;
                if length != 0 {
                    last = length;
                }
                at += 1;
                continue;
            }
            let (count, value) = match length {
                16 => (3 + bits.number(2) as usize, last),
                17 => (3 + bits.number(3) as usize, 0),
                _ => (11 + bits.number(7) as usize, 0),
            };
            lengths.get_mut(at..at + count)?.fill(value);
            at += count;
        }
        bits.all_there()?;
        Self::new(lengths)
    }

    fn pair(first: u32, second: u32, is_pair: bool) -> Self {
        let length = u32::from(is_pair);
        let root = if is_pair {
            let entries = [first << 8 | length, second << 8 | length];
            std::array::from_fn(|at| entries[at & 1])
        } else {
            [first << 8; 1 << ROOT]
        };
        Self {
            root,
            more: Vec::new(),
            only: (!is_pair).then_some(first),
        }
    }

    fn new(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0_usize; LONGEST + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        if counts[0] + 1 == lengths.len() {
            let only = lengths.iter().position(|&length| length > 0)?;
            return Some(Self::pair(only as u32, only as u32, false));
        }
        counts[0] = 0;
        let mut used = 0usize;
        let mut max_len = 0usize;
        for length in 1..=LONGEST {
            let c = counts[length];
            if c != 0 {
                used += c << (LONGEST - length);
                max_len = length;
            }
        }
        if used != 1 << LONGEST {
            return None;
        }
        let mut places = [0_usize; LONGEST + 1];
        for length in 1..max_len {
            places[length + 1] = places[length] + counts[length];
        }
        let mut code = Self {
            root: [0; 1 << ROOT],
            more: Vec::new(),
            only: None,
        };
        fn fill_sorted(lengths: &[u8], places: &mut [usize; LONGEST + 1], sorted: &mut [u16]) {
            for (symbol, &length) in lengths.iter().enumerate() {
                if length > 0 {
                    let place = &mut places[usize::from(length)];
                    sorted[*place] = symbol as u16;
                    *place += 1;
                }
            }
        }
        if lengths.len() <= 280 {
            let mut sorted = [0_u16; 280];
            fill_sorted(lengths, &mut places, &mut sorted);
            code.spread(&sorted, counts, max_len);
        } else if lengths.len() <= 536 {
            let mut sorted = [0_u16; 536];
            fill_sorted(lengths, &mut places, &mut sorted);
            code.spread(&sorted, counts, max_len);
        } else {
            let mut sorted = [0_u16; MAX_SYMBOLS];
            fill_sorted(lengths, &mut places, &mut sorted);
            code.spread(&sorted, counts, max_len);
        }
        Some(code)
    }

    fn spread(&mut self, sorted: &[u16], mut counts: [usize; LONGEST + 1], max_len: usize) {
        let mut sorted = sorted.iter();
        let mut key = 0usize;
        for length in 1..=max_len.min(ROOT) {
            let step = 1 << length;
            for &symbol in sorted.by_ref().take(counts[length]) {
                let entry = u32::from(symbol) << 8 | length as u32;
                if length == ROOT {
                    self.root[key] = entry;
                } else {
                    for slot in self.root[key..].iter_mut().step_by(step) {
                        *slot = entry;
                    }
                }
                counts[length] -= 1;
                key = next(key, length);
            }
        }
        if max_len <= ROOT {
            return;
        }
        let (mut open, mut start) = (usize::MAX, 0);
        for length in (ROOT + 1)..=max_len {
            let step = 1 << (length - ROOT);
            for &symbol in sorted.by_ref().take(counts[length]) {
                let low = key & ((1 << ROOT) - 1);
                if low != open {
                    open = low;
                    start = self.more.len();
                    let width = width_of_rest(&counts, length);
                    self.more.resize(start + (1 << width), 0);
                    self.root[low] = (start as u32) << 8 | GOES_ON | width as u32;
                }
                let entry = u32::from(symbol) << 8 | (length - ROOT) as u32;
                for slot in self.more[start + (key >> ROOT)..].iter_mut().step_by(step) {
                    *slot = entry;
                }
                counts[length] -= 1;
                key = next(key, length);
            }
        }
    }

    pub(super) fn only(&self) -> Option<u32> {
        self.only
    }

    #[inline(always)]
    pub(super) fn symbol(&self, bits: &mut Bits) -> u32 {
        let mut entry = self.root[bits.value as usize & ((1 << ROOT) - 1)];
        if entry & GOES_ON != 0 {
            bits.skip(ROOT as u32);
            let rest = bits.value as usize & ((1 << (entry & 7)) - 1);
            entry = self.more[(entry >> 8) as usize + rest];
        }
        bits.skip(entry & 15);
        entry >> 8
    }
}

fn width_of_rest(counts: &[usize; LONGEST + 1], mut length: usize) -> usize {
    let mut left = 1 << (length - ROOT);
    while length < LONGEST && left > counts[length] {
        left = (left - counts[length]) << 1;
        length += 1;
    }
    length - ROOT
}

fn next(key: usize, length: usize) -> usize {
    let mut step = 1 << (length - 1);
    while key & step != 0 {
        step >>= 1;
    }
    if step == 0 {
        key
    } else {
        (key & (step - 1)) + step
    }
}
