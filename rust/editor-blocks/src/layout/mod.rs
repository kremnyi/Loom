//! Where the blocks of the editor are, as the box classes of the Swift editor place them. Text, buttons and
//! tiles are measured by the app through [`Measure`], and every size that is the app's comes in [`Metrics`].
//!
//! A top-level block is laid out by itself and kept until it changes, so a step that changes one paragraph
//! measures that paragraph only.

mod blocks;
mod query;
mod table;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use loom_runtime::{controls::Point, model::Frame};

use crate::button_row::{ButtonRow, Fit, Style as ButtonStyle};
use crate::{Alignment, BlockId, Document, Kind, List, Marker, Paragraph, Run, Style, TableColumns};

pub use query::Placed;

/// The sizes of `rich.editor.block-metrics.loom` and the constants of the box classes.
#[derive(Clone, Debug)]
pub struct Metrics {
    /// The gap a block keeps toward its neighbor, by kind of the block and kind of the neighbor.
    pub spacing: [[f64; 7]; 7],
    pub nested_spacing: [[f64; 7]; 7],
    pub page_margin: f64,
    pub vertical_inset: f64,
    pub max_media_height: f64,
    pub media_placeholder: f64,
    pub group_placeholder: f64,
    pub media_inset: f64,
    pub caption_gap: f64,
    pub buttons: ButtonRow,
    pub button_menu_side: f64,
    pub quote_leading: f64,
    pub quote_trailing: f64,
    pub quote_lines: f64,
    pub expand_glyph_size: f64,
    pub expand_glyph_gap: f64,
    pub code_leading: f64,
    pub code_trailing: f64,
    pub code_language: f64,
    pub pull_quote_side: f64,
    pub pull_quote_edge: f64,
    pub pull_quote_author: f64,
    pub cell_padding: f64,
    pub table_bottom: f64,
}

/// A text of a block, with what changes its size.
#[derive(Clone, Copy, Debug)]
pub enum Part<'a> {
    Paragraph {
        paragraph: &'a Paragraph,
        /// The room a long list number takes, see [`Measure::marker_indent`].
        extra_indent: f64,
        /// The alignment of the table cell, which replaces the paragraph's.
        cell_alignment: Option<Alignment>,
        /// The first row of a table is bold.
        bold: bool,
    },
    CodeLanguage(&'a str),
    Code(&'a [Run]),
    /// The joined text of a folded quote, on its own lines up to the limit of the metrics.
    Preview(&'a [Run]),
    PullQuote(&'a [Run]),
    Author(&'a [Run]),
    Caption(&'a [Run]),
}

#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    pub id: &'a BlockId,
    pub part: Part<'a>,
}

/// What only the app knows: the sizes of text, buttons and mosaics. Points are relative to the text.
pub trait Measure {
    /// The height of the text at this width. An empty text has no height.
    fn height(&mut self, text: Text<'_>, width: f64) -> f64;
    /// The height of one line in the font of this text.
    fn line_height(&mut self, text: Text<'_>) -> f64;
    fn widest_line(&mut self, text: Text<'_>, width: f64) -> f64;
    fn closest_offset(&mut self, text: Text<'_>, width: f64, point: Point) -> usize;
    /// The width of the hint shown for an empty author of a pull quote.
    fn author_hint_width(&mut self) -> f64;
    /// How far a paragraph moves right because its list number is longer than the marker's room.
    fn marker_indent(&mut self, ordinal: u32, level: u32, style: Style) -> f64;
    fn button_style(&mut self, number: u32) -> ButtonStyle;
    fn button(&mut self, number: u32, width: f64, padding: f64) -> Fit<()>;
    /// The bottom of the lowest tile of a collage of this width.
    fn mosaic_bottom(&mut self, media_ids: &[String], width: f64) -> Option<f64>;
    /// Whether a size was not known since the last call. A block laid out with one is laid out again next time.
    fn missed(&mut self) -> bool {
        false
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: BlockId,
    /// The first position of the block from the start of what holds it.
    pub start: usize,
    pub size: usize,
    /// From the corner of what holds the block, a table as if not scrolled.
    pub frame: Frame,
    pub content: Content,
}

/// What a block has inside its frame. Points and frames are from the corner of the block.
#[derive(Clone, Debug)]
pub enum Content {
    /// `cell` is the alignment of the table cell around the paragraph and whether its row is the bold first one.
    Paragraph {
        text_y: f64,
        extra_indent: f64,
        cell: Option<(Alignment, bool)>,
    },
    Code {
        language: Point,
        text: Point,
        width: f64,
    },
    PullQuote {
        text: Point,
        author: Option<Point>,
        quote_height: f64,
        pill_width: f64,
        width: f64,
    },
    Quote {
        content_height: f64,
        children: Vec<Node>,
    },
    Folded {
        preview: Vec<Run>,
        preview_height: f64,
        width: f64,
    },
    Table(Box<TableNode>),
    Buttons {
        pills: Vec<Frame>,
        menu: Option<Frame>,
    },
    Media {
        area: Frame,
        caption: Point,
        width: f64,
    },
    /// A block the editor does not show.
    Hidden,
}

#[derive(Clone, Debug)]
pub struct TableNode {
    pub columns: TableColumns,
    pub rows: Vec<f64>,
    pub border: f64,
    /// The blocks of each cell of each row.
    pub cells: Vec<Vec<Vec<Node>>>,
}

#[derive(Default)]
pub struct Layout {
    blocks: Vec<Arc<Node>>,
    /// The frame and first position of each block in the page.
    places: Vec<(usize, Frame)>,
    kept: HashMap<BlockId, (Arc<Node>, Key)>,
    media_heights: HashMap<BlockId, f64>,
    stale: HashSet<BlockId>,
    ordinals: Vec<u32>,
    size: usize,
    height: f64,
}

/// What a kept block was laid out with, apart from its own content.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    width: f64,
    menu: bool,
    ordinal: u32,
}

/// The number of each block in its ordered list, and 0 for other blocks.
fn ordinals(document: &Document) -> Vec<u32> {
    let mut levels: Vec<(u32, u32)> = Vec::new();
    let number = |block: &crate::Block| {
        let Kind::Paragraph(Paragraph { list: Some(List { marker, level, .. }), .. }) = &block.kind else {
            levels.clear();
            return 0;
        };
        while levels.last().is_some_and(|(depth, _)| depth > level) {
            levels.pop();
        }
        let previous = match levels.last() {
            Some(&(depth, count)) if depth == *level => {
                levels.pop();
                count
            }
            _ => 0,
        };
        let count = if *marker == Marker::Ordered { previous + 1 } else { 0 };
        levels.push((*level, count));
        count
    };
    document.blocks.iter().map(number).collect()
}

impl Layout {
    /// Places the blocks of a page of this width. `changed` names the top-level blocks that differ since the
    /// last call, as `Answer::changed` does. `menu` says whether button rows show their menu button.
    pub fn update(
        &mut self,
        document: &Document,
        changed: &[BlockId],
        metrics: &Metrics,
        page_width: f64,
        menu: bool,
        measure: &mut impl Measure,
    ) {
        let width = (page_width - metrics.page_margin * 2.).max(1.);
        self.stale.extend(changed.iter().cloned());
        self.ordinals = ordinals(document);
        let mut kept = HashMap::with_capacity(document.blocks.len());
        let mut unsure = Vec::new();
        self.blocks.clear();
        for (block, &ordinal) in document.blocks.iter().zip(&self.ordinals) {
            let key = Key { width, menu, ordinal };
            let old = self.kept.remove(&block.id);
            let node = match &old {
                Some((node, made)) if *made == key && !self.stale.contains(&block.id) => node.clone(),
                _ => {
                    let mut builder = blocks::Builder {
                        metrics,
                        measure: &mut *measure,
                        menu,
                        media_heights: &self.media_heights,
                        before: old.as_ref().map(|(node, _)| node.as_ref()),
                    };
                    let node = Arc::new(builder.block(block, width, ordinal));
                    if measure.missed() {
                        unsure.push(block.id.clone());
                    }
                    node
                }
            };
            kept.insert(block.id.clone(), (node.clone(), key));
            self.blocks.push(node);
        }
        self.kept = kept;
        self.stale.clear();
        self.stale.extend(unsure);
        let origin = Point { x: metrics.page_margin, y: 0. };
        let heights: Vec<f64> = self.blocks.iter().map(|node| node.frame.height).collect();
        let spacing = &metrics.spacing;
        let placed = crate::BlockPlacement::stack(&document.blocks, 0, origin, width, spacing, heights.into_iter());
        self.places.clear();
        for (node, place) in self.blocks.iter_mut().zip(placed.into_iter().flatten()) {
            let inset = place.content_y - place.frame.y;
            if matches!(node.content, Content::Paragraph { text_y, .. } if text_y != inset)
                && let Content::Paragraph { text_y, .. } = &mut Arc::make_mut(node).content
            {
                *text_y = inset;
                if let Some((kept, _)) = self.kept.get_mut(&node.id) {
                    *kept = node.clone();
                }
            }
            self.places.push((place.start, place.frame));
        }
        self.height = self.places.last().map_or(0., |(_, frame)| frame.y + frame.height);
        self.size = document.size();
    }

    /// The height the app shows for a photo, a video or a slideshow. A change under half a point is dropped.
    pub fn set_media_height(&mut self, id: &BlockId, height: f64) -> bool {
        if self.media_heights.get(id).is_some_and(|old| (old - height).abs() <= 0.5) {
            return false;
        }
        self.media_heights.insert(id.clone(), height);
        self.stale.insert(id.clone());
        true
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn ordinals(&self) -> &[u32] {
        &self.ordinals
    }
}
