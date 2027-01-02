//! Whole packets to an open editor.

use super::super::BlockEditor;
use super::super::blocks::{write_blocks, write_document};
use super::super::bytes::{Reader, Writer};
use super::commands::{every_command, write_command};
use super::{every_block, every_mark, paragraph, write_marks};
use crate::{Command, Direction, Document, Kind};

pub(super) fn opened(document: &Document, marks: &[crate::Mark]) -> Option<BlockEditor> {
    let mut out = Writer::default();
    write_marks(&mut out, marks);
    write_document(&mut out, document);
    BlockEditor::open(&out.0)
}

pub(super) fn packet(operation: u8, marks: &[crate::Mark], body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Writer::default();
    out.byte(operation);
    write_marks(&mut out, marks);
    out.size(0);
    body(&mut out);
    out.0
}

pub(super) fn command(command: &Command, marks: &[crate::Mark]) -> Vec<u8> {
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
