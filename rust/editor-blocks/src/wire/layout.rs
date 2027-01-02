//! The layout: the width and the metrics of the app in, and out either the questions about sizes or where every
//! block and its inside is.

use loom_runtime::{controls::Point, model::Frame};

use super::BlockEditor;
use super::blocks::{ALIGNMENTS, write_runs};
use super::bytes::{Reader, Writer};
use super::measure::Sizes;
use crate::button_row::ButtonRow;
use crate::layout::{Content, Layout, Metrics, Placed};

/// The first byte of an answer that needs sizes.
pub(crate) const MEASURE: u8 = 0;
pub(crate) const DONE: u8 = 1;

fn spacing(input: &mut Reader) -> Option<[[f64; 7]; 7]> {
    let mut matrix = [[0.; 7]; 7];
    for number in matrix.iter_mut().flatten() {
        *number = input.number()?;
    }
    Some(matrix)
}

pub(crate) fn read_metrics(input: &mut Reader) -> Option<Metrics> {
    Some(Metrics {
        spacing: spacing(input)?,
        nested_spacing: spacing(input)?,
        page_margin: input.number()?,
        vertical_inset: input.number()?,
        max_media_height: input.number()?,
        media_placeholder: input.number()?,
        group_placeholder: input.number()?,
        media_inset: input.number()?,
        caption_gap: input.number()?,
        buttons: ButtonRow {
            height: input.number()?,
            spacing: input.number()?,
            limit: input.size()?,
            padding: input.number()?,
            minimum_padding: input.number()?,
        },
        button_menu_side: input.number()?,
        quote_leading: input.number()?,
        quote_trailing: input.number()?,
        quote_lines: input.number()?,
        expand_glyph_size: input.number()?,
        expand_glyph_gap: input.number()?,
        code_leading: input.number()?,
        code_trailing: input.number()?,
        code_language: input.number()?,
        pull_quote_side: input.number()?,
        pull_quote_edge: input.number()?,
        pull_quote_author: input.number()?,
        cell_padding: input.number()?,
        table_bottom: input.number()?,
    })
}

pub(crate) fn write_questions(questions: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Writer::default();
    out.byte(MEASURE);
    out.list(questions, |out, question| out.raw(question));
    out.0
}

pub(crate) fn write_point(out: &mut Writer, point: Point) {
    out.number(point.x);
    out.number(point.y);
}

pub(crate) fn write_frame(out: &mut Writer, frame: Frame) {
    [frame.x, frame.y, frame.width, frame.height].iter().for_each(|&number| out.number(number));
}

fn write_placed(out: &mut Writer, placed: Placed<'_>) {
    out.id(&placed.node.id);
    out.size(placed.start);
    out.size(placed.node.size);
    write_frame(out, placed.frame);
    match &placed.node.content {
        Content::Paragraph { text_y, extra_indent, cell } => {
            out.byte(0);
            out.number(*text_y);
            out.number(*extra_indent);
            out.option(*cell, |out, (alignment, bold)| {
                out.choice(&ALIGNMENTS, alignment);
                out.flag(bold);
            });
        }
        Content::Code { language, text, width } => {
            out.byte(1);
            write_point(out, *language);
            write_point(out, *text);
            out.number(*width);
        }
        Content::PullQuote { text, author, quote_height, pill_width, width } => {
            out.byte(2);
            write_point(out, *text);
            out.option(*author, write_point);
            [*quote_height, *pill_width, *width].iter().for_each(|&number| out.number(number));
        }
        Content::Quote { content_height, .. } => {
            out.byte(3);
            out.number(*content_height);
        }
        Content::Folded { preview, preview_height, width } => {
            out.byte(4);
            write_runs(out, preview);
            out.number(*preview_height);
            out.number(*width);
        }
        Content::Table(table) => {
            out.byte(5);
            out.number(table.border);
            out.number(table.columns.scroll_x());
            let widths = table.columns.widths();
            out.size(widths.len());
            for (column, width) in widths.iter().enumerate() {
                out.number(table.columns.left(column));
                out.number(*width);
            }
            out.list(&table.rows, |out, height| out.number(*height));
        }
        Content::Buttons { pills, menu } => {
            out.byte(6);
            out.list(pills, |out, pill| write_frame(out, *pill));
            out.option(*menu, write_frame);
        }
        Content::Media { area, caption, width } => {
            out.byte(7);
            write_frame(out, *area);
            write_point(out, *caption);
            out.number(*width);
        }
        Content::Hidden => out.byte(8),
    }
}

fn write_layout(layout: &Layout) -> Vec<u8> {
    let mut out = Writer::default();
    out.byte(DONE);
    out.number(layout.height());
    out.list(layout.ordinals(), |out, ordinal| out.word(*ordinal));
    let mut count = 0;
    let mut blocks = Writer::default();
    layout.visit(&mut |placed| {
        count += 1;
        write_placed(&mut blocks, placed);
    });
    out.size(count);
    out.0.append(&mut blocks.0);
    out.0
}

impl BlockEditor {
    /// The width, whether button rows have their menu, and the metrics when they are new: with them, and so
    /// with other fonts, everything is measured again.
    pub(super) fn lay_out(&mut self, input: &mut Reader) -> Option<Vec<u8>> {
        let width = input.number()?;
        let menu = input.flag()?;
        let metrics = input.option(read_metrics)?;
        input.end(())?;
        if let Some(metrics) = metrics {
            self.metrics = Some(metrics);
            self.layout = Layout::default();
            self.sizes = Sizes::default();
        }
        let metrics = self.metrics.as_ref()?;
        let document = self.editor.document();
        self.sizes.trim(document);
        let changed: Vec<_> = self.dirty.drain().collect();
        let mut asker = self.sizes.asker();
        self.layout.update(document, &changed, metrics, width, menu, &mut asker);
        self.laid = asker.questions.is_empty();
        Some(match self.laid {
            true => write_layout(&self.layout),
            false => write_questions(&asker.questions),
        })
    }
}
