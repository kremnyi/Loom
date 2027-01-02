//! What is at a point and at a position: the lookups of `BlockStack`, of the box classes and of
//! `DocumentEditor`, in page coordinates.

use std::ops::Range;
use std::sync::Arc;

use loom_runtime::{controls::Point, model::Frame};

use super::{Content, Layout, Measure, Node, Part, TableNode, Text, blocks::paragraph_part};
use crate::{Block, Document, Kind, TableSelection, button_row::nearest_index, positions::length};

/// A block where it is on the page. The frame of a block in a table is as scrolled.
#[derive(Clone, Copy)]
pub struct Placed<'a> {
    pub start: usize,
    pub frame: Frame,
    pub node: &'a Node,
}

fn contains(frame: Frame, point: Point) -> bool {
    point.x >= frame.x && point.x < frame.x + frame.width && point.y >= frame.y && point.y < frame.y + frame.height
}

fn placed(node: &Node, base: usize, x: f64, y: f64) -> Placed<'_> {
    let frame = Frame { x: x + node.frame.x, y: y + node.frame.y, ..node.frame };
    Placed { start: base + node.start, frame, node }
}

fn walk<'a>(block: Placed<'a>, visit: &mut impl FnMut(Placed<'a>)) {
    visit(block);
    let Frame { x, y, .. } = block.frame;
    match &block.node.content {
        Content::Quote { children, .. } => {
            children.iter().for_each(|child| walk(placed(child, block.start, x, y), visit));
        }
        Content::Table(table) => {
            let x = x - table.columns.scroll_x();
            for child in table.cells.iter().flatten().flatten() {
                walk(placed(child, block.start, x, y), visit);
            }
        }
        _ => {}
    }
}

/// The first block whose bottom is below the point, or the last one.
fn closest_in<M: Measure>(
    nodes: &[Node],
    base: usize,
    corner: Point,
    point: Point,
    of: &mut Finder<'_, M>,
    blocks: &[Block],
) -> usize {
    let Some(last) = nodes.len().checked_sub(1) else { return base };
    let index = nodes[..last].partition_point(|node| point.y >= corner.y + node.frame.y + node.frame.height);
    match blocks.get(index) {
        Some(block) => of.closest(placed(&nodes[index], base, corner.x, corner.y), block, point),
        None => base,
    }
}

struct Finder<'a, M> {
    measure: &'a mut M,
}

impl<M: Measure> Finder<'_, M> {
    fn offset(&mut self, block: &Block, part: Part<'_>, width: f64, origin: Point, point: Point) -> usize {
        let local = Point { x: point.x - origin.x, y: point.y - origin.y };
        self.measure.closest_offset(Text { id: &block.id, part }, width, local)
    }

    fn closest(&mut self, at: Placed<'_>, block: &Block, point: Point) -> usize {
        let Frame { x, y, width, .. } = at.frame;
        let from = |corner: Point| Point { x: x + corner.x, y: y + corner.y };
        let start = at.start;
        match (&at.node.content, &block.kind) {
            (Content::Paragraph { text_y, extra_indent, cell }, Kind::Paragraph(paragraph)) => {
                let part = paragraph_part(paragraph, *extra_indent, *cell);
                start + self.offset(block, part, width, Point { x, y: y + text_y }, point)
            }
            (Content::Code { language, text, width }, Kind::Code { language: name, runs }) => {
                let name = name.as_deref().unwrap_or_default();
                if point.y < from(*text).y {
                    start + 1 + self.offset(block, Part::CodeLanguage(name), *width, from(*language), point)
                } else {
                    let first = block.text_start(start);
                    first + self.offset(block, Part::Code(runs), *width, from(*text), point)
                }
            }
            (Content::PullQuote { text, author, width, .. }, Kind::PullQuote { runs, author: name }) => {
                match author.map(from).filter(|corner| point.y >= corner.y) {
                    Some(corner) => {
                        start + length(runs) + 2 + self.offset(block, Part::Author(name), *width, corner, point)
                    }
                    None => start + self.offset(block, Part::PullQuote(runs), *width, from(*text), point),
                }
            }
            (Content::Media { caption, width, .. }, Kind::Media(_) | Kind::Group(_)) => {
                let corner = from(*caption);
                if point.y < corner.y {
                    return start;
                }
                let runs = block.runs(crate::Field::Text).map_or(&[][..], Vec::as_slice);
                block.text_start(start) + self.offset(block, Part::Caption(runs), *width, corner, point)
            }
            (Content::Quote { children, .. }, Kind::Quote { children: blocks, .. }) => {
                closest_in(children, start, Point { x, y }, point, self, blocks)
            }
            (Content::Table(table), Kind::Table(model)) => self.in_table(at, table, model, point),
            (Content::Buttons { pills, .. }, _) => {
                start + 1 + nearest_index(point.x - x, point.y - y, pills).unwrap_or(0)
            }
            _ => start,
        }
    }

    /// The cell holding the point, or the last cell of the row beside it, or else the last cell.
    fn in_table(&mut self, at: Placed<'_>, table: &TableNode, model: &crate::Table, point: Point) -> usize {
        let x = at.frame.x - table.columns.scroll_x();
        let outside = at.start + 1;
        if table.rows.is_empty() || table.columns.widths().is_empty() {
            return outside;
        }
        let mut last = None;
        for (row, (cells, nodes)) in model.rows.iter().zip(&table.cells).enumerate() {
            for (column, (cell, nodes)) in cells.cells.iter().zip(nodes).enumerate() {
                let Some(mut frame) = table.cell(row, column) else { continue };
                frame.x += x;
                frame.y += at.frame.y;
                let beside = column + 1 == cells.cells.len() && point.y >= frame.y && point.y < frame.y + frame.height;
                let found = (nodes.as_slice(), cell.blocks.as_slice());
                if contains(frame, point) || beside {
                    return closest_in(nodes, at.start, Point { x, y: at.frame.y }, point, self, &cell.blocks);
                }
                last = Some(found);
            }
        }
        last.map_or(outside, |(nodes, blocks)| {
            closest_in(nodes, at.start, Point { x, y: at.frame.y }, point, self, blocks)
        })
    }
}

impl Layout {
    fn top(&self, index: usize) -> Option<Placed<'_>> {
        let node: &Arc<Node> = self.blocks.get(index)?;
        let &(start, frame) = self.places.get(index)?;
        Some(Placed { start, frame, node })
    }

    /// Every shown block, each before the blocks it holds.
    pub fn visit<'a>(&'a self, visit: &mut impl FnMut(Placed<'a>)) {
        (0..self.blocks.len()).filter_map(|index| self.top(index)).for_each(|block| walk(block, visit));
    }

    /// The position nearest to a point of the page. `document` is the one of the last `update`.
    pub fn closest_position(&self, document: &Document, point: Point, measure: &mut impl Measure) -> usize {
        let Some(last) = self.places.len().checked_sub(1) else { return 0 };
        let index = self.places[..last].partition_point(|(_, frame)| point.y >= frame.y + frame.height);
        match (self.top(index), document.blocks.get(index)) {
            (Some(at), Some(block)) => Finder { measure }.closest(at, block, point),
            _ => 0,
        }
    }

    /// The top-level blocks that reach between two heights.
    pub fn visible(&self, top: f64, bottom: f64) -> Range<usize> {
        let start = self.places.partition_point(|(_, frame)| frame.y + frame.height < top);
        let shown = self.places[start..].iter().take_while(|(_, frame)| frame.y <= bottom).count();
        start..start + shown
    }

    /// The button row and the button under a point.
    pub fn button_at(&self, point: Point) -> Option<(usize, usize)> {
        let mut rows = 0;
        let mut found = None;
        self.visit(&mut |block| {
            let Content::Buttons { pills, .. } = &block.node.content else { return };
            let local = Point { x: point.x - block.frame.x, y: point.y - block.frame.y };
            let pill = pills.iter().position(|frame| contains(*frame, local));
            found = found.or(pill.map(|pill| (rows, pill)));
            rows += 1;
        });
        found
    }

    /// The button row whose menu button is under a point.
    pub fn menu_button_at(&self, point: Point) -> Option<usize> {
        let mut rows = 0;
        let mut found = None;
        self.visit(&mut |block| {
            let Content::Buttons { menu, .. } = &block.node.content else { return };
            let local = Point { x: point.x - block.frame.x, y: point.y - block.frame.y };
            if menu.is_some_and(|frame| contains(frame, local)) {
                found = found.or(Some(rows));
            }
            rows += 1;
        });
        found
    }

    /// The tables of the page, quotes' ones too, each with its place.
    pub fn tables(&self) -> Vec<(Placed<'_>, &TableNode)> {
        let mut all = Vec::new();
        self.visit(&mut |block| {
            if let Content::Table(table) = &block.node.content {
                all.push((block, table.as_ref()));
            }
        });
        all
    }

    /// The row or column whose handle is under a point: the left margin of a table picks a row and the strip
    /// under its grid a column. The block index, whether it is a column, and the row or column.
    pub fn table_handle_at(&self, point: Point, metrics: &super::Metrics) -> Option<(usize, bool, usize)> {
        const SLACK: f64 = 8.;
        (0..self.blocks.len()).find_map(|index| {
            let block = self.top(index)?;
            let Content::Table(table) = &block.node.content else { return None };
            let Frame { x, y, width, height } = block.frame;
            let bottom = y + height - metrics.table_bottom;
            if point.x >= 0. && point.x < x + 4. && point.y >= y - SLACK && point.y < bottom {
                return Some((index, false, table.row_at(point.y.max(y).min(bottom - 1.) - y)));
            }
            let under = point.y >= bottom && point.y <= y + height + SLACK;
            if under && point.x >= x - SLACK && point.x <= x + width + SLACK {
                return Some((index, true, table.columns.column_at(point.x - x)?));
            }
            None
        })
    }

    /// The frames of the cells of selected rows or columns, row by row.
    pub fn selected_cells(&self, selection: &TableSelection) -> Vec<Frame> {
        let tables = self.tables();
        let Some((block, table)) = tables.iter().find(|(block, _)| block.node.id == selection.table) else {
            return Vec::new();
        };
        let (rows, columns) = (table.rows.len(), table.columns.widths().len());
        let chosen = |columns_chosen: bool, index: usize| {
            selection.columns != columns_chosen || (selection.first..=selection.last).contains(&index)
        };
        let cells = (0..rows).filter(|&row| chosen(false, row));
        let cells = cells.flat_map(|row| (0..columns).filter(|&column| chosen(true, column)).map(move |c| (row, c)));
        cells
            .filter_map(|(row, column)| table.cell(row, column))
            .map(|cell| Frame {
                x: cell.x + block.frame.x - table.columns.scroll_x(),
                y: cell.y + block.frame.y,
                ..cell
            })
            .collect()
    }

    /// The top-level block a position is in and the offset in its own text. A position past a block's text is
    /// at the start of the next block.
    pub fn box_at(&self, document: &Document, position: usize) -> Option<(usize, usize)> {
        if self.places.is_empty() {
            return None;
        }
        let after = self.places.partition_point(|&(start, _)| start <= position);
        let Some(index) = after.checked_sub(1) else { return Some((0, 0)) };
        let (start, block) = (self.places[index].0, document.blocks.get(index)?);
        let (first, length) = (block.text_start(start), block.text_length());
        if position > first + length {
            let next = index + 1 < self.places.len();
            return Some(if next { (index + 1, 0) } else { (index, length) });
        }
        Some((index, position.saturating_sub(first)))
    }

    fn scroll(&mut self, id: &crate::BlockId, change: impl FnOnce(&mut crate::TableColumns) -> bool) -> bool {
        fn find<'a>(node: &'a mut Node, id: &crate::BlockId) -> Option<&'a mut TableNode> {
            match &mut node.content {
                Content::Table(table) if node.id == *id => Some(table),
                Content::Quote { children, .. } => children.iter_mut().find_map(|child| find(child, id)),
                _ => None,
            }
        }
        fn holds(node: &Node, id: &crate::BlockId) -> bool {
            match &node.content {
                Content::Table(_) => node.id == *id,
                Content::Quote { children, .. } => children.iter().any(|child| holds(child, id)),
                _ => false,
            }
        }
        let Some(index) = self.blocks.iter().position(|node| holds(node, id)) else { return false };
        let top = self.blocks[index].id.clone();
        let kept = self.kept.remove(&top);
        let key = kept.map(|(_, key)| key);
        let changed = find(Arc::make_mut(&mut self.blocks[index]), id).is_some_and(|table| change(&mut table.columns));
        if let Some(key) = key {
            self.kept.insert(top, (self.blocks[index].clone(), key));
        }
        changed
    }

    /// Scrolls a wide table so that a column is in sight.
    pub fn reveal(&mut self, table: &crate::BlockId, column: usize) -> bool {
        self.scroll(table, |columns| columns.reveal(column))
    }

    /// Scrolls a wide table by a wheel step that is more across than down.
    pub fn wheel(&mut self, table: &crate::BlockId, delta_x: f64, delta_y: f64) -> bool {
        self.scroll(table, |columns| columns.wheel(delta_x, delta_y))
    }
}
