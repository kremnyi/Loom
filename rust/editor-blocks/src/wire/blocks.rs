//! Blocks and their texts in a packet.

use super::bytes::{Reader, Writer};
use crate::{
    Alignment, Block, ButtonAlignment, Cell, Color, Direction, Document, Group, GroupKind, Kind, List, Marker, Media,
    MediaKind, Paragraph, ParagraphFormat, Row, Run, Style, Table, VerticalAlignment,
};

pub(crate) const DIRECTIONS: [Direction; 3] = [Direction::Auto, Direction::LeftToRight, Direction::RightToLeft];
pub(crate) const STYLES: [Style; 9] = [
    Style::Heading1,
    Style::Heading2,
    Style::Heading3,
    Style::Heading4,
    Style::Heading5,
    Style::Heading6,
    Style::Body,
    Style::Caption,
    Style::PullQuote,
];
pub(crate) const ALIGNMENTS: [Alignment; 5] =
    [Alignment::Natural, Alignment::Left, Alignment::Center, Alignment::Right, Alignment::Justified];
pub(crate) const MARKERS: [Marker; 3] = [Marker::Bullet, Marker::Ordered, Marker::Checklist];
const VERTICAL: [VerticalAlignment; 3] = [VerticalAlignment::Top, VerticalAlignment::Middle, VerticalAlignment::Bottom];
pub(crate) const BUTTON_ALIGNMENTS: [ButtonAlignment; 4] =
    [ButtonAlignment::Justify, ButtonAlignment::Left, ButtonAlignment::Center, ButtonAlignment::Right];
pub(crate) const MEDIA_KINDS: [MediaKind; 5] =
    [MediaKind::File, MediaKind::Audio, MediaKind::Map, MediaKind::Image, MediaKind::Video];
pub(crate) const GROUP_KINDS: [GroupKind; 2] = [GroupKind::Collage, GroupKind::Slideshow];

pub(crate) fn write_color(out: &mut Writer, color: Color) {
    [color.red, color.green, color.blue, color.alpha].iter().for_each(|&part| out.number(part));
}

pub(crate) fn read_color(input: &mut Reader) -> Option<Color> {
    Some(Color { red: input.number()?, green: input.number()?, blue: input.number()?, alpha: input.number()? })
}

pub(crate) fn write_runs(out: &mut Writer, runs: &[Run]) {
    out.list(runs, |out, run| {
        out.text(&run.text);
        out.mark_number(run.number);
    });
}

pub(crate) fn read_runs(input: &mut Reader) -> Option<Vec<Run>> {
    input.list(|input| Some(Run { text: input.text()?, number: input.mark_number()? }))
}

pub(crate) fn write_blocks(out: &mut Writer, blocks: &[Block]) {
    out.list(blocks, write_block);
}

pub(crate) fn read_blocks(input: &mut Reader) -> Option<Vec<Block>> {
    input.deeper(|input| input.list(read_block))
}

pub(crate) fn write_document(out: &mut Writer, document: &Document) {
    out.choice(&DIRECTIONS, document.direction);
    write_blocks(out, &document.blocks);
}

pub(crate) fn read_document(input: &mut Reader) -> Option<Document> {
    Some(Document { direction: input.choice(&DIRECTIONS)?, blocks: read_blocks(input)? })
}

fn write_paragraph(out: &mut Writer, paragraph: &Paragraph) {
    let format = paragraph.format;
    out.choice(&STYLES, paragraph.style);
    out.choice(&ALIGNMENTS, format.alignment);
    for number in
        [format.first_line_indent, format.head_indent, format.spacing_before, format.spacing_after, format.line_height]
    {
        out.number(number);
    }
    out.option(paragraph.list, |out, list| {
        out.choice(&MARKERS, list.marker);
        out.word(list.level);
        out.option(list.checked, Writer::flag);
    });
    write_runs(out, &paragraph.runs);
}

fn read_paragraph(input: &mut Reader) -> Option<Paragraph> {
    Some(Paragraph {
        style: input.choice(&STYLES)?,
        format: ParagraphFormat {
            alignment: input.choice(&ALIGNMENTS)?,
            first_line_indent: input.number()?,
            head_indent: input.number()?,
            spacing_before: input.number()?,
            spacing_after: input.number()?,
            line_height: input.number()?,
        },
        list: input.option(|input| {
            Some(List { marker: input.choice(&MARKERS)?, level: input.word()?, checked: input.option(Reader::flag)? })
        })?,
        runs: read_runs(input)?,
    })
}

fn write_cell(out: &mut Writer, cell: &Cell) {
    out.id(&cell.id);
    write_blocks(out, &cell.blocks);
    out.option(cell.background, write_color);
    out.choice(&ALIGNMENTS, cell.alignment);
    out.choice(&VERTICAL, cell.vertical_alignment);
    out.flag(cell.header);
    out.word(cell.column_span);
    out.word(cell.row_span);
}

fn read_cell(input: &mut Reader) -> Option<Cell> {
    Some(Cell {
        id: input.id()?,
        blocks: read_blocks(input)?,
        background: input.option(read_color)?,
        alignment: input.choice(&ALIGNMENTS)?,
        vertical_alignment: input.choice(&VERTICAL)?,
        header: input.flag()?,
        column_span: input.word()?,
        row_span: input.word()?,
    })
}

fn write_table(out: &mut Writer, table: &Table) {
    out.list(&table.column_widths, |out, width| out.number(*width));
    out.list(&table.rows, |out, row| {
        out.id(&row.id);
        out.option(row.height, Writer::number);
        out.list(&row.cells, write_cell);
    });
    out.flag(table.compact);
    out.flag(table.bordered);
}

fn read_table(input: &mut Reader) -> Option<Table> {
    let column_widths = input.list(Reader::number)?;
    let rows = input.list(|input| {
        Some(Row { id: input.id()?, height: input.option(Reader::number)?, cells: input.list(read_cell)? })
    })?;
    let widest = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
    let columns = if column_widths.is_empty() { widest } else { column_widths.len() };
    input.grid(rows.len(), columns.max(widest))?;
    Some(Table { column_widths, rows, compact: input.flag()?, bordered: input.flag()? })
}

pub(crate) fn write_block(out: &mut Writer, block: &Block) {
    out.id(&block.id);
    match &block.kind {
        Kind::Paragraph(paragraph) => {
            out.byte(0);
            write_paragraph(out, paragraph);
        }
        Kind::Table(table) => {
            out.byte(1);
            write_table(out, table);
        }
        Kind::Code { language, runs } => {
            out.byte(2);
            out.option(language.as_deref(), Writer::text);
            write_runs(out, runs);
        }
        Kind::PullQuote { runs, author } => {
            out.byte(3);
            write_runs(out, runs);
            write_runs(out, author);
        }
        Kind::Quote { children, collapsed } => {
            out.byte(4);
            write_blocks(out, children);
            out.flag(*collapsed);
        }
        Kind::Details { title, children, expanded } => {
            out.byte(5);
            write_runs(out, title);
            write_blocks(out, children);
            out.flag(*expanded);
        }
        Kind::Buttons { buttons, alignment } => {
            out.byte(6);
            out.list(buttons, |out, number| out.mark_number(*number));
            out.choice(&BUTTON_ALIGNMENTS, *alignment);
        }
        Kind::Media(media) => {
            out.byte(7);
            out.choice(&MEDIA_KINDS, media.kind);
            out.text(&media.media_id);
            out.option(media.display_width, Writer::number);
            out.option(media.height, Writer::number);
            write_runs(out, &media.caption);
            out.flag(media.spoiler);
        }
        Kind::Group(group) => {
            out.byte(8);
            out.choice(&GROUP_KINDS, group.kind);
            out.list(&group.media_ids, |out, id| out.text(id));
            write_runs(out, &group.caption);
            out.list(&group.spoilers, |out, spoiler| out.flag(*spoiler));
        }
    }
}

pub(crate) fn read_block(input: &mut Reader) -> Option<Block> {
    let id = input.id()?;
    let kind = match input.byte()? {
        0 => Kind::Paragraph(read_paragraph(input)?),
        1 => Kind::Table(read_table(input)?),
        2 => Kind::Code { language: input.option(Reader::text)?, runs: read_runs(input)? },
        3 => Kind::PullQuote { runs: read_runs(input)?, author: read_runs(input)? },
        4 => Kind::Quote { children: read_blocks(input)?, collapsed: input.flag()? },
        5 => Kind::Details { title: read_runs(input)?, children: read_blocks(input)?, expanded: input.flag()? },
        6 => Kind::Buttons { buttons: input.list(Reader::mark_number)?, alignment: input.choice(&BUTTON_ALIGNMENTS)? },
        7 => Kind::Media(Media {
            kind: input.choice(&MEDIA_KINDS)?,
            media_id: input.text()?,
            display_width: input.option(Reader::number)?,
            height: input.option(Reader::number)?,
            caption: read_runs(input)?,
            spoiler: input.flag()?,
        }),
        8 => Kind::Group(Group {
            kind: input.choice(&GROUP_KINDS)?,
            media_ids: input.list(Reader::text)?,
            caption: read_runs(input)?,
            spoilers: input.list(Reader::flag)?,
        }),
        _ => return None,
    };
    Some(Block { id, kind })
}
