//! Packets as an app writes them, and reads them back.

mod commands;
mod layout;
mod opening;
mod session;

use super::blocks::{read_document, write_document};
use super::bytes::{Reader, Writer};
use super::mark::{read_marks, write_mark};
use crate::{
    Alignment, Atom, Block, BlockId, Button, ButtonAction, ButtonAlignment, ButtonColor, Cell, Color, Direction,
    Document, Group, GroupKind, Kind, List, Mark, Marker, Marks, MeaningOf, Media, MediaKind, NumberOf, Paragraph,
    ParagraphFormat, Row, Run, Style, Table, VerticalAlignment,
};

fn id(name: &str) -> BlockId {
    BlockId(name.into())
}

fn runs(text: &str, number: u32) -> Vec<Run> {
    vec![Run { text: text.into(), number }]
}

fn paragraph(name: &str, text: &str, number: u32) -> Block {
    let paragraph = Paragraph { runs: runs(text, number), ..Paragraph::default() };
    Block { id: id(name), kind: Kind::Paragraph(paragraph) }
}

/// One block of every kind, with numbers up to 2.
fn every_block() -> Vec<Block> {
    let styled = Paragraph {
        style: Style::Heading2,
        format: ParagraphFormat { alignment: Alignment::Justified, head_indent: 3.5, ..ParagraphFormat::default() },
        list: Some(List { marker: Marker::Checklist, level: 2, checked: Some(true) }),
        runs: vec![Run { text: "Список 🙂".into(), number: 1 }, Run { text: "x".into(), number: 2 }],
    };
    let cell = Cell {
        id: id("cell"),
        blocks: vec![paragraph("in cell", "a", 0)],
        background: Some(Color { red: 0.25, green: 0.5, blue: 0.75, alpha: 1. }),
        alignment: Alignment::Right,
        vertical_alignment: VerticalAlignment::Bottom,
        header: true,
        column_span: 1,
        row_span: 2,
    };
    let table = Table {
        column_widths: vec![120.],
        rows: vec![Row { id: id("row"), height: Some(40.), cells: vec![cell] }],
        compact: true,
        bordered: false,
    };
    let media = Media {
        kind: MediaKind::Video,
        media_id: "m".into(),
        display_width: Some(200.),
        height: None,
        caption: runs("caption", 1),
        spoiler: true,
    };
    let group = Group {
        kind: GroupKind::Slideshow,
        media_ids: vec!["a".into(), "b".into()],
        caption: Vec::new(),
        spoilers: vec![false, true],
    };
    let kinds = [
        Kind::Paragraph(styled),
        Kind::Table(table),
        Kind::Code { language: Some("rust".into()), runs: runs("fn", 0) },
        Kind::PullQuote { runs: runs("quote", 0), author: runs("who", 1) },
        Kind::Quote { children: vec![paragraph("in quote", "q", 2)], collapsed: false },
        Kind::Details { title: runs("title", 0), children: vec![paragraph("in details", "d", 0)], expanded: true },
        Kind::Buttons { buttons: vec![1, 2], alignment: ButtonAlignment::Center },
        Kind::Media(media),
        Kind::Group(group),
    ];
    kinds.into_iter().enumerate().map(|(index, kind)| Block { id: id(&format!("b{index}")), kind }).collect()
}

/// The marks of a packet; the last is a button whose label names the first two.
fn every_mark() -> Vec<Mark> {
    let bold = Mark { bold: true, italic: true, underline: true, strikethrough: true, ..Mark::default() };
    let link = Mark {
        inline_code: true,
        spoiler: true,
        font_family: Some("serif".into()),
        font_size: Some(13.),
        foreground: Some(Color { red: 1., green: 0., blue: 0., alpha: 1. }),
        highlight: Some(Color { red: 0., green: 1., blue: 0., alpha: 0.5 }),
        link: Some("https://example.org".into()),
        baseline_offset: Some(-2.),
        ..Mark::default()
    };
    let atom = |atom| Mark { atom: Some(atom), ..Mark::default() };
    let emoji = atom(Atom::Emoji { id: "5".into(), instance: "i".into(), alternative: Some("🙂".into()) });
    let formula = atom(Atom::Formula("x^2".into()));
    let label = vec![Run { text: "Open".into(), number: 1 }, Run { text: "!".into(), number: 2 }];
    let actions = [
        ButtonAction::Url("u".into()),
        ButtonAction::CopyText("c".into()),
        ButtonAction::UserProfile(-7),
        ButtonAction::Disabled,
        ButtonAction::Unsupported { kind: "k".into(), payload: "p".into() },
    ];
    let buttons = actions.map(|action| {
        let color = Some(ButtonColor::Danger);
        atom(Atom::Button(Box::new(Button { label: label.clone(), action, color, is_link: true })))
    });
    [bold, link, emoji, formula].into_iter().chain(buttons).collect()
}

fn write_marks(out: &mut Writer, marks: &[Mark]) {
    out.list(marks, write_mark);
}

#[test]
fn every_kind_of_block_comes_back_as_written() {
    let document = Document { blocks: every_block(), direction: Direction::RightToLeft };
    let mut out = Writer::default();
    write_document(&mut out, &document);
    let mut input = Reader::new(&out.0);
    input.numbers = vec![0, 1, 2];
    let read = read_document(&mut input).and_then(|read| input.end(read));
    assert_eq!(read, Some(document));
    for length in 0..out.0.len() {
        let mut input = Reader::new(&out.0[..length]);
        input.numbers = vec![0, 1, 2];
        assert_eq!(read_document(&mut input).and_then(|read| input.end(read)), None, "cut at {length}");
    }
}

#[test]
fn every_mark_has_one_number_and_keeps_its_meaning() {
    let every = every_mark();
    let mut out = Writer::default();
    write_marks(&mut out, &every);
    let mut marks = Marks::default();
    let mut input = Reader::new(&out.0);
    assert_eq!(read_marks(&mut input, &mut marks).and_then(|()| input.end(())), Some(()));
    let numbers = input.numbers.clone();
    assert_eq!(numbers.len(), every.len() + 1);
    assert_eq!(marks.meaning_of(numbers[1]), Some(&every[0]));
    assert_eq!(marks.meaning_of(numbers[3]), Some(&every[2]));
    assert_eq!(marks.number_of(&every[1]), numbers[2]);
    assert_eq!(marks.number_of(&Mark::default()), 0);
    assert_eq!(marks.meaning_of(0), None);
    let Some(Some(Atom::Button(button))) = marks.meaning_of(numbers[5]).map(|mark| mark.atom.as_ref()) else {
        panic!("a button");
    };
    assert_eq!(button.label.iter().map(|run| run.number).collect::<Vec<_>>(), [numbers[1], numbers[2]]);
}

#[test]
fn a_count_larger_than_the_packet_is_refused_before_room_is_made() {
    for count in [u32::MAX, 5] {
        let mut out = Writer::default();
        out.byte(0);
        out.word(count);
        assert_eq!(read_document(&mut Reader::new(&out.0)), None);
    }
    let mut deep = Writer::default();
    deep.byte(0);
    for _ in 0..80 {
        deep.word(1);
        deep.text("q");
        deep.byte(4);
    }
    deep.0.extend([0; 800]);
    assert_eq!(read_document(&mut Reader::new(&deep.0)), None);
}

fn table(name: &str, rows: usize, widths: usize, cells: usize) -> Block {
    let cell = |at: usize| Cell {
        id: id(&format!("{name}c{at}")),
        blocks: Vec::new(),
        background: None,
        alignment: Alignment::Left,
        vertical_alignment: VerticalAlignment::Top,
        header: false,
        column_span: 1,
        row_span: 1,
    };
    let row = |at: usize| Row {
        id: id(&format!("{name}r{at}")),
        height: None,
        cells: if at == 0 { (0..cells).map(cell).collect() } else { Vec::new() },
    };
    let table =
        Table { column_widths: vec![120.; widths], rows: (0..rows).map(row).collect(), compact: false, bordered: true };
    Block { id: id(name), kind: Kind::Table(table) }
}

fn accepted(blocks: Vec<Block>) -> bool {
    let mut out = Writer::default();
    write_document(&mut out, &Document { blocks, direction: Direction::Auto });
    read_document(&mut Reader::new(&out.0)).is_some()
}

#[test]
fn the_tables_of_a_packet_have_so_many_places_together() {
    assert!(accepted(vec![table("a", 2_048, 64, 0)]));
    assert!(!accepted(vec![table("a", 2_048, 65, 0)]));
    assert!(!accepted(vec![table("a", 2_048, 64, 0), table("b", 1, 1, 0)]));
    assert!(accepted(vec![table("a", 201, 51, 0)]));
    assert!(!accepted(vec![table("a", 3_000, 0, 50)]));
}
