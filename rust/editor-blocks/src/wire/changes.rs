//! What a step answers, in a packet.

use super::blocks::{write_block, write_runs};
use super::bytes::Writer;
use super::commands::FIELDS;
use super::mark::write_mark;
use crate::marks::Told;
use crate::{BlockId, Changes, Marks, MeaningOf};

/// The numbers of the marks the app was not told of, each with its meaning.
pub(crate) fn write_defined(out: &mut Writer, marks: &Marks, numbers: &[u32]) {
    out.list(numbers, |out, &number| {
        out.word(number);
        match marks.meaning_of(number) {
            Some(mark) => write_mark(out, mark),
            None => write_mark(out, &Default::default()),
        }
    });
}

/// What an answer holds besides the changes: the chosen tile of a group and the number the next letter gets.
pub(crate) struct Chosen<'a> {
    pub tile: Option<&'a (BlockId, usize)>,
    pub typing: Option<u32>,
}

pub(crate) fn write_changes(out: &mut Writer, changes: &Changes, chosen: Chosen, marks: &Marks, told: &Told) {
    write_defined(out, marks, &told.defined);
    out.option(changes.order.as_deref(), |out, order| out.list(order, Writer::id));
    out.list(&changes.changed, write_block);
    out.list(&changes.edits, |out, edit| {
        out.list(&edit.path, Writer::id);
        out.choice(&FIELDS, edit.field);
        out.size(edit.from);
        out.size(edit.to);
        write_runs(out, &edit.runs);
    });
    out.size(changes.anchor);
    out.size(changes.head);
    out.option(changes.marked, |out, (start, length)| {
        out.size(start);
        out.size(length);
    });
    out.option(changes.table_selection.as_ref(), |out, selection| {
        out.id(&selection.table);
        out.flag(selection.columns);
        out.size(selection.first);
        out.size(selection.last);
    });
    out.option(chosen.tile, |out, (group, tile)| {
        out.id(group);
        out.size(*tile);
    });
    out.flag(changes.can_undo);
    out.flag(changes.can_redo);
    out.option(chosen.typing, Writer::word);
    out.list(&told.freed, |out, number| out.word(*number));
}
