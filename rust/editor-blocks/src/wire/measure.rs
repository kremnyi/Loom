//! Measuring without a call into the app in the middle of a step. A size the app has not told is written down
//! as a question and stands as nothing; the answer to the packet is then the questions, and the app asks
//! again with the sizes. A question is sent back with its size, byte for byte.

use std::collections::{HashMap, HashSet};

use loom_runtime::controls::Point;

use super::blocks::{ALIGNMENTS, STYLES, write_runs};
use super::bytes::{Reader, Writer};
use crate::button_row::{Fit, Style as ButtonStyle};
use crate::layout::{Measure, Part, Text};
use crate::{BlockId, Document, Style};

const HEIGHT: u8 = 0;
const LINE_HEIGHT: u8 = 1;
const WIDEST_LINE: u8 = 2;
const CLOSEST_OFFSET: u8 = 3;
const AUTHOR_HINT: u8 = 4;
const MARKER_INDENT: u8 = 5;
const BUTTON_STYLE: u8 = 6;
const BUTTON: u8 = 7;
const MOSAIC: u8 = 8;

/// How many sizes of one block, and of no block, are kept when the next ones come. One packet's sizes are
/// never dropped among themselves: a layout that needs them all would ask for ever.
const KEPT_OF_A_BLOCK: usize = 64;
const KEPT_OF_NONE: usize = 20_000;

#[derive(Clone, Copy)]
pub(super) enum Value {
    Number(f64),
    Offset(usize),
    Style(ButtonStyle),
    Fit { width: f64, truncated: bool },
    Bottom(Option<f64>),
}

/// What the app measured, by the block it is of and by the question.
#[derive(Default)]
pub(crate) struct Sizes {
    pub(super) known: HashMap<Option<BlockId>, HashMap<Vec<u8>, Value>>,
    /// How many blocks may have sizes before those that are gone are looked for.
    most_blocks: usize,
}

fn block_of(question: &[u8]) -> Option<BlockId> {
    let mut input = Reader::new(question);
    match input.byte()? {
        HEIGHT..=CLOSEST_OFFSET => input.id(),
        _ => None,
    }
}

impl Sizes {
    pub(crate) fn read(&mut self, input: &mut Reader) -> Option<()> {
        let count = input.count()?;
        if count > 0 {
            self.known
                .retain(|block, known| known.len() < if block.is_some() { KEPT_OF_A_BLOCK } else { KEPT_OF_NONE });
        }
        for _ in 0..count {
            let question = input.raw()?;
            let value = match *question.first()? {
                HEIGHT | LINE_HEIGHT | WIDEST_LINE | AUTHOR_HINT | MARKER_INDENT => Value::Number(input.number()?),
                CLOSEST_OFFSET => Value::Offset(input.size()?),
                BUTTON_STYLE => Value::Style(ButtonStyle { is_link: input.flag()?, badge_reserve: input.number()? }),
                BUTTON => Value::Fit { width: input.number()?, truncated: input.flag()? },
                MOSAIC => Value::Bottom(input.option(Reader::number)?),
                _ => return None,
            };
            self.known.entry(block_of(question)).or_default().insert(question.to_vec(), value);
        }
        Some(())
    }

    pub(crate) fn forget(&mut self, block: &BlockId) {
        self.known.remove(&Some(block.clone()));
    }

    /// Drops the sizes of blocks that are gone, whenever the blocks with sizes have doubled.
    pub(crate) fn trim(&mut self, document: &Document) {
        if self.known.len() <= self.most_blocks.max(1_000) {
            return;
        }
        let mut there = Vec::new();
        super::ids(&document.blocks, &mut there);
        let there: HashSet<BlockId> = there.into_iter().collect();
        self.known.retain(|block, _| block.as_ref().is_none_or(|block| there.contains(block)));
        self.most_blocks = self.known.len() * 2;
    }

    pub(crate) fn asker(&self) -> Asker<'_> {
        Asker { sizes: self, questions: Vec::new(), asked: HashSet::new(), missed: false }
    }
}

pub(crate) struct Asker<'a> {
    sizes: &'a Sizes,
    pub questions: Vec<Vec<u8>>,
    asked: HashSet<Vec<u8>>,
    missed: bool,
}

fn question(kind: u8) -> Writer {
    let mut out = Writer::default();
    out.byte(kind);
    out
}

fn of_text(kind: u8, text: Text<'_>) -> Writer {
    let mut out = question(kind);
    out.id(text.id);
    match text.part {
        Part::Paragraph { extra_indent, cell_alignment, bold, .. } => {
            out.byte(0);
            out.number(extra_indent);
            out.option(cell_alignment, |out, alignment| out.choice(&ALIGNMENTS, alignment));
            out.flag(bold);
        }
        Part::CodeLanguage(_) => out.byte(1),
        Part::Code(_) => out.byte(2),
        Part::Preview(runs) => {
            out.byte(3);
            write_runs(&mut out, runs);
        }
        Part::PullQuote(_) => out.byte(4),
        Part::Author(_) => out.byte(5),
        Part::Caption(_) => out.byte(6),
    }
    out
}

impl Asker<'_> {
    fn ask(&mut self, block: Option<&BlockId>, question: Writer) -> Option<Value> {
        let found = self.sizes.known.get(&block.cloned()).and_then(|known| known.get(&question.0));
        if found.is_none() {
            self.missed = true;
            if self.asked.insert(question.0.clone()) {
                self.questions.push(question.0);
            }
        }
        found.copied()
    }

    fn size(&mut self, block: Option<&BlockId>, question: Writer) -> f64 {
        match self.ask(block, question) {
            Some(Value::Number(number)) => number,
            _ => 0.,
        }
    }
}

impl Measure for Asker<'_> {
    fn height(&mut self, text: Text<'_>, width: f64) -> f64 {
        let mut out = of_text(HEIGHT, text);
        out.number(width);
        self.size(Some(text.id), out)
    }

    fn line_height(&mut self, text: Text<'_>) -> f64 {
        self.size(Some(text.id), of_text(LINE_HEIGHT, text))
    }

    fn widest_line(&mut self, text: Text<'_>, width: f64) -> f64 {
        let mut out = of_text(WIDEST_LINE, text);
        out.number(width);
        self.size(Some(text.id), out)
    }

    fn closest_offset(&mut self, text: Text<'_>, width: f64, point: Point) -> usize {
        let mut out = of_text(CLOSEST_OFFSET, text);
        [width, point.x, point.y].iter().for_each(|&number| out.number(number));
        match self.ask(Some(text.id), out) {
            Some(Value::Offset(offset)) => offset,
            _ => 0,
        }
    }

    fn author_hint_width(&mut self) -> f64 {
        self.size(None, question(AUTHOR_HINT))
    }

    fn marker_indent(&mut self, ordinal: u32, level: u32, style: Style) -> f64 {
        let mut out = question(MARKER_INDENT);
        out.word(ordinal);
        out.word(level);
        out.choice(&STYLES, style);
        self.size(None, out)
    }

    fn button_style(&mut self, number: u32) -> ButtonStyle {
        let mut out = question(BUTTON_STYLE);
        out.word(number);
        match self.ask(None, out) {
            Some(Value::Style(style)) => style,
            _ => ButtonStyle { is_link: false, badge_reserve: 0. },
        }
    }

    fn button(&mut self, number: u32, width: f64, padding: f64) -> Fit<()> {
        let mut out = question(BUTTON);
        out.word(number);
        out.number(width);
        out.number(padding);
        let (width, truncated) = match self.ask(None, out) {
            Some(Value::Fit { width, truncated }) => (width, truncated),
            _ => (0., false),
        };
        Fit { attachment: (), width, truncated }
    }

    fn mosaic_bottom(&mut self, media_ids: &[String], width: f64) -> Option<f64> {
        let mut out = question(MOSAIC);
        out.list(media_ids, |out, id| out.text(id));
        out.number(width);
        match self.ask(None, out) {
            Some(Value::Bottom(bottom)) => bottom,
            _ => None,
        }
    }

    fn missed(&mut self) -> bool {
        std::mem::take(&mut self.missed)
    }
}
