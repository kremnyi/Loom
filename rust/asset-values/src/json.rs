use crate::record::rises;
use crate::values::Values;
use crate::writer::Writer;
use crate::{Limits, tag};
use loom_wire_bytes::json::{Number, NumberMode, Scanner, ValueStart};
use std::borrow::Cow;

const MOST_LAYOUTS: usize = 1_024;
const MOST_SIBLINGS: usize = 16;

#[derive(Default)]
struct Layout<'a> {
    raw: &'a [u8],
    place: [u32; 2],
    first_longer: usize,
    next_sibling: usize,
    is_sorted: bool,
}

pub fn json(input: &[u8], limits: Limits, requires_record: bool, unique_keys: bool) -> Option<Vec<u8>> {
    if input.len() > limits.input_bytes {
        return None;
    }
    let text = str::from_utf8(input).ok()?;
    let node_cap = limits.nodes.min(input.len().div_ceil(8)).max(8);
    let mut parser = Parser {
        text,
        scanner: Scanner::from_text(text, true),
        remaining: limits.nodes,
        widget_state: limits == Limits::WIDGET_STATE,
        requires_record,
        is_sorted: true,
        unescaped: String::new(),
        end: input.len(),
        layouts: Vec::new(),
        writer: Writer::for_json(node_cap),
    };
    parser.scanner.skip_whitespace();
    if requires_record && parser.scanner.byte() != Some(b'{') {
        return None;
    }
    parser.value(limits.depth)?;
    parser.scanner.skip_whitespace();
    if !parser.scanner.is_at_end() {
        return None;
    }
    if parser.is_sorted {
        return Some(parser.writer.finish_sorted(text, &parser.unescaped));
    }
    let (nodes, edges) = parser.writer.into_parts();
    let (reply, has_repeated_keys) = Values::new(&nodes, &edges, text, &parser.unescaped).sorted(false);
    (!unique_keys || !has_repeated_keys).then_some(reply)
}

struct Parser<'a> {
    text: &'a str,
    scanner: Scanner<'a>,
    remaining: usize,
    widget_state: bool,
    requires_record: bool,
    is_sorted: bool,
    unescaped: String,
    end: usize,
    layouts: Vec<Layout<'a>>,
    writer: Writer,
}

impl<'a> Parser<'a> {
    #[inline(always)]
    fn value(&mut self, depth: usize) -> Option<()> {
        self.remaining = self.remaining.checked_sub(1)?;
        let mut start = self.widget_state.then(|| self.scanner.clone());
        match self.scanner.read_value_start(depth > 0 || self.requires_record, NumberMode::SafeIntegers, false)? {
            ValueStart::Null => self.writer.node(tag::NULL, 0, 0, 0),
            ValueStart::Bool(flag) => self.writer.node(if flag { tag::YES } else { tag::NO }, 0, 0, 0),
            ValueStart::Number(Number::Int(mut integer)) => {
                if let Some(start) = &mut start
                    && integer.unsigned_abs() >= 1 << 53
                    && let Some(Number::Int(exact)) = start.read_number(NumberMode::ExactIntegers)
                {
                    integer = exact;
                }
                self.writer.node(tag::INT, 0, 0, integer as u64);
            }
            ValueStart::Number(Number::Double(number)) => self.writer.node(tag::DOUBLE, 0, 0, number.to_bits()),
            ValueStart::String(text) => {
                let [start, size] = self.text(text);
                self.writer.node(tag::STRING, start, size, 0);
            }
            ValueStart::Array => self.list(depth)?,
            ValueStart::Object => self.record(depth)?,
        }
        Some(())
    }

    #[inline(never)]
    fn list(&mut self, depth: usize) -> Option<()> {
        let place = self.writer.open();
        let mut is_ended = self.scanner.take(b']');
        while !is_ended {
            self.value(depth.checked_sub(1)?)?;
            self.writer.child([0, 0]);
            is_ended = self.scanner.take_container_end(b']', true)?;
        }
        self.writer.close(tag::LIST, place);
        Some(())
    }

    #[inline(never)]
    fn record(&mut self, depth: usize) -> Option<()> {
        let place = self.writer.open();
        let mut layout = if self.text.len() >= 128 {
            if self.layouts.is_empty() {
                self.layouts.push(Layout::default());
            }
            0
        } else {
            usize::MAX
        };
        let mut previous = None;
        let mut is_ended = self.scanner.take(b'}');
        while !is_ended {
            let key = if let Some((next, key, is_sorted)) = self.next_key(layout, previous)? {
                layout = next;
                if !is_sorted {
                    self.is_sorted = false;
                }
                key
            } else {
                let key = self.key()?;
                if self.is_sorted
                    && let Some(previous) = previous
                    && !rises(self.slice(previous), self.slice(key))
                {
                    self.is_sorted = false;
                }
                layout = usize::MAX;
                key
            };
            previous = Some(key);
            self.value(depth.checked_sub(1)?)?;
            self.writer.child(key);
            is_ended = self.scanner.take_container_end(b'}', true)?;
        }
        self.writer.close(tag::RECORD, place);
        Some(())
    }

    fn next_key(&mut self, layout: usize, previous: Option<[u32; 2]>) -> Option<Option<(usize, [u32; 2], bool)>> {
        if layout == usize::MAX {
            return Some(None);
        }
        let mut prior = None;
        let mut candidate = self.layouts[layout].first_longer;
        let mut siblings = 0;
        while candidate != 0 {
            let entry = &self.layouts[candidate];
            if self.scanner.take_all(entry.raw) {
                self.scanner.skip_whitespace();
                return Some(Some((candidate, entry.place, entry.is_sorted)));
            }
            prior = Some(candidate);
            candidate = entry.next_sibling;
            siblings += 1;
        }
        let index = self.layouts.len();
        if siblings >= MOST_SIBLINGS || index >= MOST_LAYOUTS {
            return Some(None);
        }
        let start = self.scanner.cursor();
        let key = self.key()?;
        let raw = &self.text.as_bytes()[start..self.scanner.cursor()];
        let is_sorted = match previous {
            Some(previous) => rises(self.slice(previous), self.slice(key)),
            None => true,
        };
        match prior {
            Some(prior) => self.layouts[prior].next_sibling = index,
            None => self.layouts[layout].first_longer = index,
        }
        self.layouts.push(Layout { raw, place: key, first_longer: 0, next_sibling: 0, is_sorted });
        Some(Some((index, key, is_sorted)))
    }

    fn key(&mut self) -> Option<[u32; 2]> {
        let key = self.scanner.read_string(false)?;
        let place = self.text(key);
        self.scanner.take_member_separator().then_some(place)
    }

    fn text(&mut self, text: Cow<str>) -> [u32; 2] {
        let start = match &text {
            Cow::Borrowed(text) => self.scanner.cursor() - 1 - text.len(),
            Cow::Owned(text) => {
                self.unescaped.push_str(text);
                self.end + self.unescaped.len() - text.len()
            }
        };
        [start as u32, text.len() as u32]
    }

    fn slice(&self, place: [u32; 2]) -> &str {
        let [start, size] = [place[0] as usize, place[1] as usize];
        let source = start.checked_sub(self.end).map_or_else(|| &self.text[start..], |rest| &self.unescaped[rest..]);
        &source[..size]
    }
}
