//! The packet that opens an editor: `OPENING`, the marks the document uses, and the document. A number in it
//! is a place in its list of marks, from 1; 0 is plain text. A button's label names marks listed before the
//! button.

use std::collections::{HashMap, HashSet};

use super::blocks::{read_document, write_document};
use super::bytes::{Numbering, Reader, Writer};
use super::mark::{read_marks, write_mark};
use crate::{Atom, Document, Marks, MeaningOf};

/// The first byte of the packet. `BlockEditor::open` takes what follows it.
pub const OPENING: u8 = 2;

/// The whole packet, from a document whose numbers are of `marks`. `None` for a number that `marks` does not
/// know, and for a button whose label leads back to itself. The limits of depth and of table places are the
/// reader's.
pub fn write_opening(marks: &Marks, document: &Document) -> Option<Vec<u8>> {
    let mut used = Writer(Vec::new(), Numbering::Noted(Vec::new()));
    write_document(&mut used, document);
    let Numbering::Noted(used) = used.1 else { return None };
    let (listed, places) = listing(marks, used)?;
    let mut out = Writer(Vec::new(), Numbering::Places(places));
    out.byte(OPENING);
    out.list(&listed, |out, &number| {
        if let Some(mark) = marks.meaning_of(number) {
            write_mark(out, mark);
        }
    });
    write_document(&mut out, document);
    Some(out.0)
}

/// The numbers to list, each after those its label names, and the place of each.
fn listing(marks: &Marks, used: Vec<u32>) -> Option<(Vec<u32>, HashMap<u32, u32>)> {
    let mut listed = Vec::new();
    let mut places = HashMap::from([(0, 0)]);
    let mut opened = HashSet::new();
    let mut waiting: Vec<u32> = used.into_iter().rev().collect();
    while let Some(&number) = waiting.last() {
        if places.contains_key(&number) {
            waiting.pop();
            continue;
        }
        let label = match &marks.meaning_of(number)?.atom {
            Some(Atom::Button(button)) => button.label.as_slice(),
            _ => &[],
        };
        let before = waiting.len();
        waiting.extend(label.iter().rev().map(|run| run.number).filter(|number| !places.contains_key(number)));
        if waiting.len() == before {
            waiting.pop();
            listed.push(number);
            places.insert(number, u32::try_from(listed.len()).ok()?);
        } else if !opened.insert(number) {
            return None;
        }
    }
    Some((listed, places))
}

/// The table and the document of a packet of `write_opening`; the numbers of the document are of the table.
pub fn read_opening(packet: &[u8]) -> Option<(Marks, Document)> {
    match packet.split_first()? {
        (&OPENING, rest) => read(rest),
        _ => None,
    }
}

pub(super) fn read(packet: &[u8]) -> Option<(Marks, Document)> {
    let mut input = Reader::new(packet);
    let mut marks = Marks::default();
    read_marks(&mut input, &mut marks)?;
    let document = read_document(&mut input)?;
    input.end((marks, document))
}
