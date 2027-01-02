//! The packets by which an app works with the editor. A packet to `lay` is an operation, the marks its numbers
//! name, the sizes the app measured since the last one, and the fields of the operation. Wrong input is
//! refused whole, with no step taken.

mod blocks;
mod bytes;
mod changes;
mod commands;
mod layout;
mod mark;
mod measure;
mod opening;
mod query;

use std::collections::HashSet;

pub(crate) use bytes::{Reader, Writer};
pub(crate) use mark::write_mark;
pub use opening::{OPENING, read_opening, write_opening};

use crate::layout::{Layout, Metrics};
use crate::{Block, BlockId, Command, Editor, Kind, Marks, Numbers};
use measure::Sizes;

const COMMAND: u8 = 0;
const LAYOUT: u8 = 1;
const QUERY: u8 = 2;
const CHANGES: u8 = 3;

/// An editor with what the bridge keeps for it: the table of its numbers, its layout and the sizes it was told.
pub struct BlockEditor {
    editor: Editor,
    marks: Marks,
    layout: Layout,
    sizes: Sizes,
    metrics: Option<Metrics>,
    /// The top-level blocks that differ since the last layout.
    dirty: HashSet<BlockId>,
    /// Whether the layout is of the document as it is now.
    laid: bool,
}

fn ids(blocks: &[Block], into: &mut Vec<BlockId>) {
    for block in blocks {
        into.push(block.id.clone());
        match &block.kind {
            Kind::Quote { children, .. } | Kind::Details { children, .. } => ids(children, into),
            Kind::Table(table) => {
                table.rows.iter().flat_map(|row| &row.cells).for_each(|cell| ids(&cell.blocks, into));
            }
            _ => {}
        }
    }
}

impl BlockEditor {
    /// From the marks and the document an app opens with: a packet of `write_opening` without its first byte.
    pub fn open(packet: &[u8]) -> Option<Self> {
        let (mut marks, document) = opening::read(packet)?;
        let mut numbers = Numbers::default();
        marks.publish(&mut numbers);
        Some(Self {
            editor: Editor::new(numbers, document),
            marks,
            layout: Layout::default(),
            sizes: Sizes::default(),
            metrics: None,
            dirty: HashSet::new(),
            laid: false,
        })
    }

    pub fn lay(&mut self, packet: &[u8]) -> Option<Vec<u8>> {
        let (&operation, rest) = packet.split_first()?;
        let mut input = Reader::new(rest);
        mark::read_marks(&mut input, &mut self.marks)?;
        self.marks.publish(self.editor.numbers_mut());
        self.sizes.read(&mut input)?;
        match operation {
            COMMAND => {
                let mut command = commands::read_command(&mut input)?;
                input.end(())?;
                match &mut command {
                    Command::Paste { blocks, .. } => self.marks.renew_emoji(blocks),
                    Command::SetParagraphStyle(_) => {
                        self.editor.plain_fonts = self.marks.without_fonts(self.editor.selected_numbers());
                    }
                    _ => {}
                }
                self.marks.publish(self.editor.numbers_mut());
                self.editor.execute(command);
                Some(self.answer())
            }
            CHANGES => input.end(()).map(|()| self.answer()),
            LAYOUT => self.lay_out(&mut input),
            QUERY => self.query(&mut input),
            _ => None,
        }
    }

    fn answer(&mut self) -> Vec<u8> {
        let changes = self.editor.changes();
        let mut stale = Vec::new();
        ids(&changes.changed, &mut stale);
        stale.extend(changes.edits.iter().flat_map(|edit| edit.path.iter().cloned()));
        stale.iter().for_each(|id| self.sizes.forget(id));
        self.dirty.extend(changes.changed.iter().map(|block| block.id.clone()));
        self.dirty.extend(changes.edits.iter().filter_map(|edit| edit.path.first().cloned()));
        if changes.order.is_some() || !changes.changed.is_empty() || !changes.edits.is_empty() {
            self.laid = false;
        }
        let typing = self.editor.typing_number();
        let mut held = self.editor.told_numbers().clone();
        held.extend(typing);
        let told = self.marks.keep(held, self.editor.numbers_mut());
        let mut out = Writer::default();
        let chosen = changes::Chosen { tile: self.editor.tile.as_ref(), typing };
        changes::write_changes(&mut out, &changes, chosen, &self.marks, &told);
        out.0
    }
}

#[cfg(test)]
mod tests;
