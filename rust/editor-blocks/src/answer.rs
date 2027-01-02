//! What a step answers, for an app that draws a copy of the blocks: the ranges and blocks that changed, the
//! selection, and the numbers nothing holds any more.

use std::collections::{HashMap, HashSet};

use crate::diff::edits_between;
use crate::{Block, BlockId, Document, Edit, Editor, Field, Kind, TableSelection};

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The top-level blocks of the document. One that is not in it is gone.
    pub order: Vec<BlockId>,
    /// The top-level blocks that are new or differ from the last answer, whole.
    pub changed: Vec<Block>,
    pub anchor: usize,
    pub head: usize,
    pub marked: Option<(usize, usize)>,
    pub table_selection: Option<TableSelection>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Numbers that no block, no kept undo step and no composition holds, and that no held number points to.
    pub freed: Vec<u32>,
}

/// What the steps since the last answer changed. An app applies `edits` to its blocks, puts the blocks of
/// `changed` in the place of those with the same id or adds them, and takes `order` when there is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Changes {
    /// The top-level blocks of the document, when they are not those of the last answer in the same order.
    pub order: Option<Vec<BlockId>>,
    /// The top-level blocks that are new or whose structure differs from the last answer, whole.
    pub changed: Vec<Block>,
    /// The texts that differ inside top-level blocks that are not in `changed`.
    pub edits: Vec<Edit>,
    pub anchor: usize,
    pub head: usize,
    pub marked: Option<(usize, usize)>,
    pub table_selection: Option<TableSelection>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Numbers that no block, no kept undo step and no composition holds, and that no held number points to.
    pub freed: Vec<u32>,
}

/// What the app was told last.
#[derive(Default)]
pub(crate) struct Told {
    order: Vec<BlockId>,
    blocks: HashMap<BlockId, Block>,
    numbers: HashSet<u32>,
}

pub(crate) fn numbers_of(blocks: &[Block], into: &mut HashSet<u32>) {
    for block in blocks {
        for field in [Field::Text, Field::Author, Field::Title] {
            into.extend(block.runs(field).into_iter().flatten().map(|run| run.number));
        }
        match &block.kind {
            Kind::Buttons { buttons, .. } => into.extend(buttons),
            Kind::Quote { children, .. } | Kind::Details { children, .. } => numbers_of(children, into),
            Kind::Table(table) => {
                table.rows.iter().flat_map(|row| &row.cells).for_each(|cell| numbers_of(&cell.blocks, into));
            }
            _ => {}
        }
    }
}

impl Editor {
    /// The numbers the last answer counted as held.
    pub(crate) fn told_numbers(&self) -> &HashSet<u32> {
        &self.told.numbers
    }

    /// Sets another document. It is no step of undo, and the steps before it are dropped: they replace blocks
    /// of the old document.
    pub(crate) fn open(&mut self, document: Document) {
        self.forget_steps();
        self.document.replace(document);
        self.restart();
    }

    fn held_numbers(&mut self) -> HashSet<u32> {
        let mut held = HashSet::new();
        numbers_of(&self.document.blocks, &mut held);
        held.extend(self.step_numbers());
        for blocks in self.waiting_blocks() {
            numbers_of(blocks, &mut held);
        }
        held.extend(self.typed_as);
        held.extend(self.marked.as_ref().map(|marked| marked.number));
        self.numbers.include_references(&mut held);
        held
    }

    /// The blocks the app was not told of yet, or that differ from what it was told.
    fn changed_blocks(&mut self) -> (Option<Vec<BlockId>>, Vec<Block>, Vec<Edit>) {
        let touched = std::mem::take(&mut self.document.touched);
        let blocks = &self.document.blocks;
        let told = &mut self.told;
        let reordered =
            told.order.len() != blocks.len() || told.order.iter().zip(blocks).any(|(id, block)| *id != block.id);
        let (mut changed, mut edits) = (Vec::new(), Vec::new());
        if reordered || touched.all || !touched.ids.is_empty() {
            let code = self.numbers.empty.code;
            for block in blocks {
                let seen = touched.all || touched.ids.contains(&block.id);
                match told.blocks.get_mut(&block.id) {
                    Some(old) if !seen || old == block => continue,
                    Some(old) => {
                        match edits_between(old, block, code) {
                            Some(found) => edits.extend(found),
                            None => changed.push(block.clone()),
                        }
                        old.clone_from(block);
                    }
                    None => {
                        told.blocks.insert(block.id.clone(), block.clone());
                        changed.push(block.clone());
                    }
                }
            }
        }
        if !reordered {
            return (None, changed, edits);
        }
        told.order = blocks.iter().map(|block| block.id.clone()).collect();
        if told.blocks.len() > told.order.len() {
            let present: HashSet<&BlockId> = told.order.iter().collect();
            told.blocks.retain(|id, _| present.contains(id));
        }
        (Some(told.order.clone()), changed, edits)
    }

    /// The changes of the steps since the last answer. The first answer gives the whole document.
    pub fn changes(&mut self) -> Changes {
        let (order, changed, edits) = self.changed_blocks();
        let held = self.held_numbers();
        let mut freed: Vec<u32> = self.told.numbers.difference(&held).copied().collect();
        freed.sort_unstable();
        freed.iter().for_each(|number| self.numbers.remove(*number));
        self.told.numbers = held;
        Changes {
            order,
            changed,
            edits,
            anchor: self.anchor,
            head: self.head,
            marked: self.marked(),
            table_selection: self.table_selection.clone(),
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
            freed,
        }
    }

    /// As `changes`, with every block that differs given whole.
    pub fn answer(&mut self) -> Answer {
        let changes = self.changes();
        let edited = changes.edits.iter().filter_map(|edit| edit.path.first());
        let differ: HashSet<&BlockId> = changes.changed.iter().map(|block| &block.id).chain(edited).collect();
        let blocks = &self.document.blocks;
        let changed = match differ.is_empty() {
            true => Vec::new(),
            false => blocks.iter().filter(|block| differ.contains(&block.id)).cloned().collect(),
        };
        Answer {
            order: blocks.iter().map(|block| block.id.clone()).collect(),
            changed,
            anchor: changes.anchor,
            head: changes.head,
            marked: changes.marked,
            table_selection: changes.table_selection,
            can_undo: changes.can_undo,
            can_redo: changes.can_redo,
            freed: changes.freed,
        }
    }
}
