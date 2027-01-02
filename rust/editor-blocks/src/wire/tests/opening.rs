//! The whole packet that opens an editor, written from a table and read back.

use super::super::BlockEditor;
use super::super::bytes::Writer;
use super::session::{command, document, opened, packet};
use super::{every_block, every_mark, id, write_marks};
use crate::{
    Atom, Block, Button, ButtonAction, ButtonAlignment, Command, Direction, Document, Kind, Mark, Marks, MeaningOf,
    NumberOf, OPENING, Paragraph, Run, read_opening, write_opening,
};

fn renumbered(runs: &mut [Run], to: &[u32]) {
    runs.iter_mut().for_each(|run| run.number = to[run.number as usize]);
}

/// Every number `n` of the blocks becomes `to[n]`.
fn renumber(blocks: &mut [Block], to: &[u32]) {
    for block in blocks {
        match &mut block.kind {
            Kind::Paragraph(paragraph) => renumbered(&mut paragraph.runs, to),
            Kind::Code { runs, .. } => renumbered(runs, to),
            Kind::PullQuote { runs, author } => {
                renumbered(runs, to);
                renumbered(author, to);
            }
            Kind::Quote { children, .. } => renumber(children, to),
            Kind::Details { title, children, .. } => {
                renumbered(title, to);
                renumber(children, to);
            }
            Kind::Table(table) => {
                let cells = table.rows.iter_mut().flat_map(|row| &mut row.cells);
                cells.for_each(|cell| renumber(&mut cell.blocks, to));
            }
            Kind::Buttons { buttons, .. } => buttons.iter_mut().for_each(|number| *number = to[*number as usize]),
            Kind::Media(media) => renumbered(&mut media.caption, to),
            Kind::Group(group) => renumbered(&mut group.caption, to),
        }
    }
}

/// The number each of `listed` has in `table`, by its place in `listed`; a label names places before its own.
fn numbered(table: &mut Marks, listed: &[Mark]) -> Vec<u32> {
    let mut to = vec![0];
    for mark in listed {
        let mut mark = mark.clone();
        if let Some(Atom::Button(button)) = &mut mark.atom {
            renumbered(&mut button.label, &to);
        }
        to.push(table.number_of(&mark));
    }
    to
}

fn button(label: Vec<Run>) -> Mark {
    let button = Button { label, action: ButtonAction::Disabled, color: None, is_link: false };
    Mark { atom: Some(Atom::Button(Box::new(button))), ..Mark::default() }
}

/// Every block and every mark, with a button in the label of a button.
fn everything() -> (Vec<Mark>, Vec<Block>) {
    let mut listed = every_mark();
    let inner = listed.len() as u32;
    listed.push(button(vec![Run { text: "in".into(), number: inner }]));
    let all = listed.len() as u32;
    let mut blocks = every_block();
    let runs = (0..=all).rev().map(|number| Run { text: "x".into(), number }).collect();
    let paragraph = Paragraph { runs, ..Paragraph::default() };
    blocks.push(Block { id: id("all"), kind: Kind::Paragraph(paragraph) });
    let kind = Kind::Buttons { buttons: vec![all, inner], alignment: ButtonAlignment::Left };
    blocks.push(Block { id: id("buttons"), kind });
    (listed, blocks)
}

/// A table that has other marks before those of `listed`, and the document in its numbers.
fn in_a_used_table(listed: &[Mark], blocks: &[Block]) -> (Marks, Document) {
    let mut table = Marks::default();
    for size in 1..40 {
        table.number_of(&Mark { font_size: Some(f64::from(size) + 100.), ..Mark::default() });
    }
    let to = numbered(&mut table, listed);
    let mut blocks = blocks.to_vec();
    renumber(&mut blocks, &to);
    (table, Document { blocks, direction: Direction::RightToLeft })
}

fn assert_means(read: (Marks, Document), listed: &[Mark], blocks: &[Block]) {
    let (mut table, found) = read;
    let to = numbered(&mut table, listed);
    let mut blocks = blocks.to_vec();
    renumber(&mut blocks, &to);
    assert_eq!(found.blocks, blocks);
    for (mark, number) in listed.iter().zip(&to[1..]) {
        let meaning = table.meaning_of(*number).expect("a listed mark");
        assert_eq!(meaning.atom.is_some(), mark.atom.is_some());
    }
}

#[test]
fn every_block_and_mark_is_written_and_read_back() {
    let (listed, blocks) = everything();
    let (table, document) = in_a_used_table(&listed, &blocks);
    let packet = write_opening(&table, &document).expect("every number is known");
    assert_eq!(packet[0], OPENING);
    assert!(BlockEditor::open(&packet[1..]).is_some());
    let read = read_opening(&packet).expect("the reader takes what the writer made");
    assert_eq!(read.1.direction, Direction::RightToLeft);
    assert_eq!(write_opening(&read.0, &read.1), Some(packet));
    assert_means(read, &listed, &blocks);
}

#[test]
fn only_the_marks_in_use_are_listed_each_after_those_of_its_label() {
    let mut table = Marks::default();
    table.number_of(&Mark { underline: true, ..Mark::default() });
    let bold = Mark { bold: true, ..Mark::default() };
    let inner = table.number_of(&bold);
    let italic = Mark { italic: true, ..Mark::default() };
    table.number_of(&italic);
    let outer = button(vec![Run { text: "b".into(), number: inner }]);
    let number = table.number_of(&outer);
    let blocks =
        vec![Block { id: id("r"), kind: Kind::Buttons { buttons: vec![number], alignment: ButtonAlignment::Left } }];
    let written = write_opening(&table, &Document { blocks, direction: Direction::Auto }).unwrap();
    let mut head = Writer::default();
    head.byte(OPENING);
    write_marks(&mut head, &[bold, button(vec![Run { text: "b".into(), number: 1 }])]);
    assert_eq!(written[..head.0.len()], head.0);
    assert_eq!(written[written.len() - 9..], [1, 0, 0, 0, 2, 0, 0, 0, 1], "one button, place 2, its alignment");
}

#[test]
fn a_number_the_table_does_not_know_is_refused() {
    let mut table = Marks::default();
    let mut plain = document("text");
    plain.blocks[0] = super::paragraph("p", "text", 7);
    assert_eq!(write_opening(&table, &plain), None, "in a run");
    let row = Kind::Buttons { buttons: vec![7], alignment: ButtonAlignment::Left };
    let row = Document { blocks: vec![Block { id: id("r"), kind: row }], direction: Direction::Auto };
    assert_eq!(write_opening(&table, &row), None, "a button");
    let named = table.number_of(&button(vec![Run { text: "b".into(), number: 7 }]));
    plain.blocks[0] = super::paragraph("p", "text", named);
    assert_eq!(write_opening(&table, &plain), None, "in a label");
}

#[test]
fn a_button_whose_label_leads_back_to_itself_is_refused() {
    let mut table = Marks::default();
    let first = table.number_of(&button(vec![Run { text: "a".into(), number: 2 }]));
    let second = table.number_of(&button(vec![Run { text: "b".into(), number: first }]));
    assert_eq!((first, second), (1, 2));
    let mut text = document("text");
    text.blocks[0] = super::paragraph("p", "text", first);
    assert_eq!(write_opening(&table, &text), None);
}

#[test]
fn cut_long_and_foreign_packets_are_refused() {
    let (listed, blocks) = everything();
    let (table, document) = in_a_used_table(&listed, &blocks);
    let packet = write_opening(&table, &document).unwrap();
    for length in 0..packet.len() {
        assert!(read_opening(&packet[..length]).is_none(), "cut at {length}");
    }
    let mut long = packet.clone();
    long.push(0);
    assert!(read_opening(&long).is_none());
    let mut foreign = packet.clone();
    foreign[0] = 1;
    assert!(read_opening(&foreign).is_none());
    let mut unlisted = Writer::default();
    unlisted.byte(OPENING);
    write_marks(&mut unlisted, &[]);
    super::write_document(&mut unlisted, &Document { blocks: vec![super::paragraph("p", "t", 1)], ..document });
    assert!(read_opening(&unlisted.0).is_none(), "a place past the list");
}

const WHOLE: u8 = 13;

fn whole(editor: &mut BlockEditor) -> Vec<u8> {
    let answer = editor.lay(&packet(2, &[], |out| out.byte(WHOLE))).expect("the whole document");
    assert_eq!(answer[..2], [1, OPENING]);
    answer[1..].to_vec()
}

#[test]
fn the_whole_document_of_an_edited_editor_opens_an_equal_editor() {
    let (listed, blocks) = everything();
    let mut editor = opened(&Document { blocks, direction: Direction::Auto }, &listed).unwrap();
    let bold = Mark { bold: true, ..Mark::default() };
    for step in [Command::Select { anchor: 0, head: 0 }, Command::TypeAs(1), Command::InsertText("new ".into())] {
        editor.lay(&command(&step, std::slice::from_ref(&bold))).unwrap();
    }
    let packet = whole(&mut editor);
    let (table, found) = read_opening(&packet).unwrap();
    let typed = found.blocks[0].runs(crate::Field::Text).and_then(|runs| runs.first()).expect("typed text");
    assert_eq!((typed.text.as_str(), table.meaning_of(typed.number)), ("new ", Some(&bold)));
    let mut again = BlockEditor::open(&packet[1..]).expect("it opens");
    assert_eq!(whole(&mut again), packet);
    assert_eq!(again.editor.document().blocks.len(), editor.editor.document().blocks.len());
}

#[test]
fn the_whole_document_holds_the_composed_text() {
    let mut editor = opened(&document("ab"), &[]).unwrap();
    editor.lay(&command(&Command::Select { anchor: 2, head: 2 }, &[])).unwrap();
    let composing = Command::Mark { text: "xy".into(), selected: (2, 0) };
    editor.lay(&command(&composing, &[])).unwrap();
    assert!(editor.editor.marked().is_some());
    let (_, found) = read_opening(&whole(&mut editor)).unwrap();
    assert_eq!(found.blocks, [super::paragraph("p", "axyb", 0)]);
    assert!(editor.editor.marked().is_some(), "a question takes no step");
}
