//! Little-endian reading and writing. Every count and length is checked against the bytes left before room is
//! made for it.

use std::collections::HashMap;

use crate::BlockId;

/// How deep blocks may lie inside blocks; the reader calls itself that deep.
const DEEPEST: usize = 64;
/// The most places the tables of one packet may have together: a repair gives each empty one a cell. The
/// editor and the app set no limit on rows or columns, so this one only keeps a small packet from taking
/// hundreds of megabytes.
const MOST_PLACES: usize = 1 << 17;

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    /// The numbers of the marks the packet listed: a packet names them from 1, and 0 is plain text.
    pub numbers: Vec<u32>,
    depth: usize,
    places: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, numbers: vec![0], depth: 0, places: MOST_PLACES }
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.data.split_first_chunk()?;
        self.data = rest;
        Some(*head)
    }

    pub(crate) fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    pub(crate) fn flag(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub(crate) fn word(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    pub(crate) fn size(&mut self) -> Option<usize> {
        self.word().map(|word| word as usize)
    }

    pub(crate) fn long(&mut self) -> Option<i64> {
        self.take().map(i64::from_le_bytes)
    }

    pub(crate) fn number(&mut self) -> Option<f64> {
        self.take().map(f64::from_le_bytes).filter(|number| number.is_finite())
    }

    /// The number of a mark of this editor, from its place in the packet's list.
    pub(crate) fn mark_number(&mut self) -> Option<u32> {
        let index = self.size()?;
        self.numbers.get(index).copied()
    }

    pub(crate) fn raw(&mut self) -> Option<&'a [u8]> {
        let length = self.size()?;
        let (head, rest) = self.data.split_at_checked(length)?;
        self.data = rest;
        Some(head)
    }

    pub(crate) fn text(&mut self) -> Option<String> {
        String::from_utf8(self.raw()?.to_vec()).ok()
    }

    pub(crate) fn id(&mut self) -> Option<BlockId> {
        self.text().map(BlockId)
    }

    /// A count of items of at least one byte each.
    pub(crate) fn count(&mut self) -> Option<usize> {
        let count = self.size()?;
        (count <= self.data.len()).then_some(count)
    }

    pub(crate) fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.count()?;
        let mut items = Vec::new();
        for _ in 0..count {
            items.push(item(self)?);
        }
        Some(items)
    }

    pub(crate) fn option<T>(&mut self, item: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        match self.flag()? {
            true => item(self).map(Some),
            false => Some(None),
        }
    }

    pub(crate) fn choice<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        all.get(usize::from(self.byte()?)).copied()
    }

    pub(crate) fn deeper<T>(&mut self, body: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth == DEEPEST {
            return None;
        }
        self.depth += 1;
        let read = body(self);
        self.depth -= 1;
        read
    }

    /// Counts the grid of one more table.
    pub(crate) fn grid(&mut self, rows: usize, columns: usize) -> Option<()> {
        self.places = self.places.checked_sub(rows.checked_mul(columns)?)?;
        Some(())
    }

    pub(crate) fn end<T>(&self, value: T) -> Option<T> {
        self.data.is_empty().then_some(value)
    }
}

#[derive(Default)]
pub(crate) struct Writer(pub Vec<u8>, pub Numbering);

/// What is written for the number of a mark.
#[derive(Default)]
pub(crate) enum Numbering {
    #[default]
    Own,
    /// The number itself, which is also kept here.
    Noted(Vec<u32>),
    /// The place of the mark in the packet's list.
    Places(HashMap<u32, u32>),
}

impl Writer {
    pub(crate) fn byte(&mut self, byte: u8) {
        self.0.push(byte);
    }

    pub(crate) fn flag(&mut self, flag: bool) {
        self.byte(flag.into());
    }

    pub(crate) fn word(&mut self, word: u32) {
        self.0.extend(word.to_le_bytes());
    }

    pub(crate) fn size(&mut self, size: usize) {
        self.word(u32::try_from(size).unwrap_or(u32::MAX));
    }

    pub(crate) fn mark_number(&mut self, number: u32) {
        let written = match &mut self.1 {
            Numbering::Own => number,
            Numbering::Noted(used) => {
                used.push(number);
                number
            }
            Numbering::Places(places) => places.get(&number).copied().unwrap_or(u32::MAX),
        };
        self.word(written);
    }

    pub(crate) fn long(&mut self, long: i64) {
        self.0.extend(long.to_le_bytes());
    }

    pub(crate) fn number(&mut self, number: f64) {
        self.0.extend(number.to_le_bytes());
    }

    pub(crate) fn raw(&mut self, bytes: &[u8]) {
        self.size(bytes.len());
        self.0.extend(bytes);
    }

    pub(crate) fn text(&mut self, text: &str) {
        self.raw(text.as_bytes());
    }

    pub(crate) fn id(&mut self, id: &BlockId) {
        self.text(&id.0);
    }

    pub(crate) fn list<T>(&mut self, items: &[T], mut item: impl FnMut(&mut Self, &T)) {
        self.size(items.len());
        items.iter().for_each(|one| item(self, one));
    }

    pub(crate) fn option<T>(&mut self, value: Option<T>, item: impl FnOnce(&mut Self, T)) {
        self.flag(value.is_some());
        if let Some(value) = value {
            item(self, value);
        }
    }

    pub(crate) fn choice<T: PartialEq>(&mut self, all: &[T], value: T) {
        let index = all.iter().position(|one| *one == value);
        self.byte(index.and_then(|index| u8::try_from(index).ok()).unwrap_or(u8::MAX));
    }
}
