//! Whole packets to an open editor.

use std::collections::HashSet;

use super::super::BlockEditor;
use super::super::blocks::{write_blocks, write_document};
use super::super::bytes::{Reader, Writer};
use super::commands::{every_command, write_command};
use super::{every_block, every_mark, id, paragraph, write_marks};
use crate::{
    Alignment, Atom, Block, Button, ButtonAction, ButtonAlignment, Cell, Command, Direction, Document, Kind, Mark,
    MeaningOf, Paragraph, Row, Run, Style, Table, VerticalAlignment,
};

pub(super) fn opened(document: &Document, marks: &[Mark]) -> Option<BlockEditor> {
    let mut out = Writer::default();
    write_marks(&mut out, marks);
    write_document(&mut out, document);
    BlockEditor::open(&out.0)
}

pub(super) fn packet(operation: u8, marks: &[Mark], body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Writer::default();
    out.byte(operation);
    write_marks(&mut out, marks);
    out.size(0);
    body(&mut out);
    out.0
}

pub(super) fn command(command: &Command, marks: &[Mark]) -> Vec<u8> {
    packet(0, marks, |out| write_command(out, command))
}

pub(super) fn document(text: &str) -> Document {
    Document { blocks: vec![paragraph("p", text, 0)], direction: Direction::Auto }
}

#[test]
fn a_letter_in_a_long_paragraph_crosses_as_a_small_range() {
    let text = "a".repeat(20_000);
    let mut editor = opened(&document(&text), &[]).unwrap();
    let whole = editor.lay(&packet(3, &[], |_| {})).unwrap();
    assert!(whole.len() > 20_000);
    let select = Command::Select { anchor: 10_001, head: 10_001 };
    editor.lay(&command(&select, &[])).unwrap();
    let typed = editor.lay(&command(&Command::InsertText("b".into()), &[])).unwrap();
    assert!(typed.len() < 80, "{} bytes", typed.len());
}

#[test]
fn every_command_meets_a_document_of_every_block() {
    let document = Document { blocks: every_block(), direction: Direction::Auto };
    let marks = every_mark();
    let mut editor = opened(&document, &marks).unwrap();
    for anchor in [0, 3, 40, 70, 100, 200] {
        for one in every_command() {
            let select = Command::Select { anchor, head: anchor + 2 };
            editor.lay(&command(&select, &[])).unwrap();
            assert!(editor.lay(&command(&one, &marks[..2])).is_some(), "{one:?} at {anchor}");
        }
    }
}

#[test]
fn cut_changed_and_oversized_packets_are_refused_without_a_step() {
    let mut editor = opened(&document("text"), &[]).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    let whole = command(&Command::Paste { blocks: vec![paragraph("q", "x", 0)], present_media: Vec::new() }, &[]);
    for length in 0..whole.len() {
        assert_eq!(editor.lay(&whole[..length]), None, "cut at {length}");
    }
    for at in 0..whole.len() {
        for byte in [0, 1, 2, 7, 255] {
            let mut other = whole.clone();
            other[at] = byte;
            let _ = editor.lay(&other);
        }
    }
    let mut huge = packet(0, &[], |out| out.byte(1));
    huge.extend(u32::MAX.to_le_bytes());
    assert_eq!(editor.lay(&huge), None);
    assert_eq!(editor.lay(&[9, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    assert!(editor.lay(&packet(3, &[], |_| {})).is_some());
    let mut out = Writer::default();
    write_marks(&mut out, &[]);
    out.byte(0);
    write_blocks(&mut out, &every_block());
    assert!(BlockEditor::open(&out.0).is_none(), "numbers that are not listed");
}

#[test]
fn a_mark_is_defined_once_and_freed_when_nothing_holds_it() {
    let mut editor = opened(&document("word"), &[]).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    let bold = crate::Mark { bold: true, ..crate::Mark::default() };
    editor.lay(&command(&Command::Select { anchor: 1, head: 1 }, &[])).unwrap();
    let typed = editor.lay(&command(&Command::TypeAs(1), std::slice::from_ref(&bold))).unwrap();
    let mut input = Reader::new(&typed);
    assert_eq!((input.word(), input.word()), (Some(1), Some(1)), "one mark, number 1");
    let again = editor.lay(&command(&Command::Select { anchor: 2, head: 2 }, &[])).unwrap();
    let mut input = Reader::new(&again);
    assert_eq!(input.word(), Some(0), "told already");
    assert_eq!(again[again.len() - 8..], [1, 0, 0, 0, 1, 0, 0, 0], "one number freed");
}

fn reopened(editor: &BlockEditor) {
    let grown = editor.editor.document();
    let again = opened(grown, &[]).expect("the editor opens what it made");
    assert_eq!(again.editor.document(), grown);
}

#[test]
fn a_table_grown_past_the_size_of_a_new_one_opens_again() {
    let mut editor = opened(&document(""), &[]).unwrap();
    editor.lay(&command(&Command::InsertTable { rows: 200, columns: 50 }, &[])).unwrap();
    for _ in 0..3 {
        editor.lay(&command(&Command::InsertRow { above: false }, &[])).unwrap();
        editor.lay(&command(&Command::InsertColumn { left: false }, &[])).unwrap();
    }
    let blocks = &editor.editor.document().blocks;
    let table = blocks.iter().find_map(|block| match &block.kind {
        Kind::Table(table) => Some(table),
        _ => None,
    });
    assert_eq!(table.map(|table| (table.rows.len(), table.column_widths.len())), Some((203, 53)));
    reopened(&editor);
}

#[test]
fn quotes_wrapped_again_and_again_open_again() {
    let mut editor = opened(&document("word"), &[]).unwrap();
    for _ in 0..20 {
        editor.lay(&command(&Command::SelectAll, &[])).unwrap();
        editor.lay(&command(&Command::Quote, &[])).unwrap();
    }
    assert!(opened(editor.editor.document(), &[]).is_some());
}

#[test]
fn an_answer_names_the_chosen_tile_until_it_is_let_go() {
    let document = Document { blocks: every_block(), direction: Direction::Auto };
    let mut editor = opened(&document, &every_mark()).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    let mut named = Writer::default();
    named.byte(1);
    named.text("b8");
    named.size(1);
    let mut choose = || {
        let answer = editor.lay(&command(&Command::SelectTile { block: super::id("b8"), tile: 1 }, &[])).unwrap();
        answer.windows(named.0.len()).any(|part| part == named.0)
    };
    assert!(choose());
    assert!(!choose());
    assert!(choose());
    let cleared = editor.lay(&command(&Command::ClearChosen, &[])).unwrap();
    assert!(!cleared.windows(named.0.len()).any(|part| part == named.0));
}

fn send(editor: &mut BlockEditor, command_sent: Command, marks: &[Mark]) {
    editor.lay(&command(&command_sent, marks)).unwrap();
}

fn paste(editor: &mut BlockEditor, blocks: Vec<Block>, marks: &[Mark]) {
    send(editor, Command::Paste { blocks, present_media: Vec::new() }, marks);
}

fn instances(editor: &BlockEditor, runs: &[Run], found: &mut Vec<String>) {
    for run in runs {
        emoji_of(editor, run.number, found);
    }
}

fn emoji_of(editor: &BlockEditor, number: u32, found: &mut Vec<String>) {
    match editor.marks.meaning_of(number).and_then(|mark| mark.atom.as_ref()) {
        Some(Atom::Emoji { instance, .. }) => found.push(instance.clone()),
        Some(Atom::Button(button)) => instances(editor, &button.label, found),
        _ => {}
    }
}

/// The instance of every emoji drawn, in the order of the document.
fn drawn(editor: &BlockEditor, blocks: &[Block], found: &mut Vec<String>) {
    for block in blocks {
        match &block.kind {
            Kind::Paragraph(paragraph) => instances(editor, &paragraph.runs, found),
            Kind::Quote { children, .. } => drawn(editor, children, found),
            Kind::Table(table) => {
                table.rows.iter().flat_map(|row| &row.cells).for_each(|cell| drawn(editor, &cell.blocks, found));
            }
            Kind::Buttons { buttons, .. } => buttons.iter().for_each(|&number| emoji_of(editor, number, found)),
            _ => {}
        }
    }
}

fn all_drawn(editor: &BlockEditor) -> Vec<String> {
    let mut found = Vec::new();
    drawn(editor, &editor.editor.document().blocks, &mut found);
    found
}

fn assert_all_differ(found: &[String], count: usize) {
    let differ: HashSet<&String> = found.iter().collect();
    assert_eq!((found.len(), differ.len()), (count, count), "{found:?}");
}

fn emoji_and_buttons() -> [Mark; 3] {
    let atom = |atom| Mark { atom: Some(atom), ..Mark::default() };
    let emoji = atom(Atom::Emoji { id: "5".into(), instance: "typed".into(), alternative: None });
    let label = vec![Run { text: "Go ".into(), number: 0 }, Run { text: "❤️".into(), number: 1 }];
    let button =
        |action| atom(Atom::Button(Box::new(Button { label: label.clone(), action, color: None, is_link: false })));
    [emoji, button(ButtonAction::Disabled), button(ButtonAction::Url("u".into()))]
}

fn greeting(name: &str) -> Block {
    let runs = vec![Run { text: "Hi ".into(), number: 0 }, Run { text: "❤️".into(), number: 1 }];
    Block { id: id(name), kind: Kind::Paragraph(Paragraph { runs, ..Paragraph::default() }) }
}

#[test]
fn every_pasted_emoji_is_an_object_of_its_own() {
    let marks = emoji_and_buttons();
    let cell = Cell {
        id: id("c"),
        blocks: vec![greeting("in cell")],
        background: None,
        alignment: Alignment::Left,
        vertical_alignment: VerticalAlignment::Top,
        header: false,
        column_span: 1,
        row_span: 1,
    };
    let table = Table {
        column_widths: vec![120.],
        rows: vec![Row { id: id("r"), height: None, cells: vec![cell] }],
        compact: false,
        bordered: true,
    };
    let pasted = [
        greeting("a"),
        Block { id: id("t"), kind: Kind::Table(table) },
        Block { id: id("q"), kind: Kind::Quote { children: vec![greeting("in quote")], collapsed: false } },
        Block { id: id("b"), kind: Kind::Buttons { buttons: vec![2], alignment: ButtonAlignment::Center } },
        paragraph("inline", "x", 3),
    ];
    for block in pasted {
        let mut editor = opened(&Document { blocks: vec![greeting("p")], direction: Direction::Auto }, &marks).unwrap();
        for _ in 0..2 {
            send(&mut editor, Command::Select { anchor: 1000, head: 1000 }, &[]);
            paste(&mut editor, vec![block.clone()], &marks);
        }
        assert_all_differ(&all_drawn(&editor), 3);
    }
}

#[test]
fn a_pasted_emoji_takes_no_instance_that_is_held() {
    let marks = emoji_and_buttons();
    let one_paste = |editor: &mut BlockEditor| paste(editor, vec![greeting("g")], &marks);
    let mut editor = opened(&document(""), &[]).unwrap();
    one_paste(&mut editor);
    send(&mut editor, Command::Undo, &[]);
    one_paste(&mut editor);
    send(&mut editor, Command::Undo, &[]);
    send(&mut editor, Command::Redo, &[]);
    one_paste(&mut editor);
    assert_all_differ(&all_drawn(&editor), 2);

    let held = all_drawn(&editor);
    let draft: Vec<Mark> = held
        .iter()
        .map(|instance| {
            let atom = Atom::Emoji { id: "5".into(), instance: instance.clone(), alternative: None };
            Mark { atom: Some(atom), ..Mark::default() }
        })
        .collect();
    let blocks = vec![paragraph("d", "❤️", 1), paragraph("e", "❤️", 2)];
    let mut again = opened(&Document { blocks, direction: Direction::Auto }, &draft).unwrap();
    one_paste(&mut again);
    one_paste(&mut again);
    assert_all_differ(&all_drawn(&again), 4);
}

#[test]
fn a_paragraph_style_takes_the_chosen_font_off_and_keeps_the_rest() {
    let styled = Mark { bold: true, font_family: Some("Courier".into()), font_size: Some(11.), ..Mark::default() };
    let sized = Mark { bold: true, font_size: Some(30.), ..Mark::default() };
    let blocks = vec![
        Block {
            id: id("p"),
            kind: Kind::Paragraph(Paragraph {
                runs: vec![Run { text: "one".into(), number: 1 }, Run { text: "two".into(), number: 2 }],
                ..Paragraph::default()
            }),
        },
        paragraph("other", "kept", 1),
    ];
    let document = Document { blocks, direction: Direction::Auto };
    let styles = [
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
    let seen = |editor: &BlockEditor, at: usize| {
        let Kind::Paragraph(paragraph) = &editor.editor.document().blocks[at].kind else { panic!("a paragraph") };
        let runs = paragraph.runs.iter().map(|run| (run.text.clone(), editor.marks.meaning_of(run.number).cloned()));
        runs.collect::<Vec<_>>()
    };
    for style in styles {
        let mut editor = opened(&document, &[styled.clone(), sized.clone()]).unwrap();
        let before = seen(&editor, 0);
        send(&mut editor, Command::Select { anchor: 2, head: 2 }, &[]);
        send(&mut editor, Command::SetParagraphStyle(style), &[]);
        let bold = Mark { bold: true, ..Mark::default() };
        assert_eq!(seen(&editor, 0), [("onetwo".to_string(), Some(bold))], "{style:?}");
        assert_eq!(seen(&editor, 1), [("kept".to_string(), Some(styled.clone()))], "{style:?}");
        send(&mut editor, Command::Undo, &[]);
        assert_eq!(seen(&editor, 0), before, "{style:?}");
    }
}

#[test]
fn an_unchanged_editor_writes_its_opening_as_the_same_bytes() {
    let marks = every_mark();
    let numbered = |name: &str, number: u32| paragraph(name, "text", number);
    let mut blocks: Vec<Block> = (1..=9).rev().map(|number| numbered(&format!("p{number}"), number)).collect();
    blocks.extend(every_block());
    let document = Document { blocks, direction: Direction::Auto };
    let query = packet(2, &[], |out| out.byte(13));
    let mut editor = opened(&document, &marks).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    let first = editor.lay(&query).unwrap();
    assert_eq!(editor.lay(&query).as_ref(), Some(&first));
    assert_eq!(opened(&document, &marks).unwrap().lay(&query).as_ref(), Some(&first));
    editor.lay(&command(&Command::Select { anchor: 2, head: 30 }, &[])).unwrap();
    assert_eq!(editor.lay(&query).as_ref(), Some(&first));
    editor.lay(&command(&Command::Select { anchor: 3, head: 3 }, &[])).unwrap();
    editor.lay(&command(&Command::InsertText("b".into()), &[])).unwrap();
    assert_ne!(editor.lay(&query).as_ref(), Some(&first));
    editor.lay(&command(&Command::Undo, &[])).unwrap();
    assert_eq!(editor.lay(&query).as_ref(), Some(&first));
}
