//! The layout as an app asks for it: sizes it is asked for, then frames.

use super::super::BlockEditor;
use super::super::bytes::{Reader, Writer};
use super::session::{command, document, opened, packet};
use super::{every_block, every_mark, id, paragraph, table};
use crate::{Command, Direction, Document, Kind};

fn metrics(out: &mut Writer) {
    for _ in 0..98 {
        out.number(4.);
    }
    for number in [16., 4., 320., 60., 200., 8., 4.] {
        out.number(number);
    }
    out.number(32.);
    out.number(8.);
    out.size(8);
    out.number(7.);
    out.number(6.);
    for number in [28., 16., 8., 3., 16., 6., 16., 8., 4., 12., 8., 2., 6., 20.] {
        out.number(number);
    }
}

/// What the app measures: every line is 20 high, whatever is asked.
fn size(out: &mut Writer, question: &[u8]) {
    match question[0] {
        3 => out.size(2),
        6 => {
            out.flag(false);
            out.number(0.);
        }
        7 => {
            out.number(50.);
            out.flag(false);
        }
        8 => out.option(Some(150.), Writer::number),
        _ => out.number(20.),
    }
}

/// Asks until the answer is not a question; gives the answer and how many times it asked.
fn asked(editor: &mut BlockEditor, operation: u8, body: impl Fn(&mut Writer, usize)) -> (Vec<u8>, usize) {
    let mut sizes = Vec::new();
    for round in 0..8 {
        let mut out = Writer::default();
        out.byte(operation);
        out.size(0);
        out.list(&std::mem::take(&mut sizes), |out, question: &Vec<u8>| {
            out.raw(question);
            size(out, question);
        });
        body(&mut out, round);
        let answer = editor.lay(&out.0).expect("an answer");
        if answer[0] != 0 {
            return (answer, round);
        }
        let mut input = Reader::new(&answer[1..]);
        sizes = input.list(|input| input.raw().map(<[u8]>::to_vec)).expect("questions");
        assert!(!sizes.is_empty());
    }
    panic!("still asking");
}

/// The metrics go with the first packet alone.
fn lay_out(out: &mut Writer, round: usize) {
    out.number(600.);
    out.flag(true);
    out.option((round == 0).then_some(()), |out, ()| metrics(out));
}

fn without_metrics(out: &mut Writer, _: usize) {
    out.number(600.);
    out.flag(true);
    out.flag(false);
}

fn height(answer: &[u8]) -> f64 {
    Reader::new(&answer[1..]).number().expect("a height")
}

#[test]
fn the_layout_asks_for_sizes_and_then_gives_frames() {
    let document = Document { blocks: every_block(), direction: Direction::Auto };
    let mut editor = opened(&document, &every_mark()).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    let (frames, rounds) = asked(&mut editor, 1, lay_out);
    assert!(rounds > 0 && height(&frames) > 100.);
    assert_eq!(asked(&mut editor, 1, without_metrics), (frames, 0));
    let at_point = |out: &mut Writer, _| {
        out.byte(3);
        out.number(40.);
        out.number(10.);
    };
    let (position, _) = asked(&mut editor, 2, at_point);
    assert_eq!(position.len(), 5);
}

#[test]
fn a_step_asks_for_the_changed_paragraph_alone() {
    let mut editor = opened(&document("word"), &[]).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    asked(&mut editor, 1, lay_out);
    editor.lay(&command(&Command::InsertText("a".into()), &[])).unwrap();
    let near = |out: &mut Writer| {
        out.byte(3);
        out.number(0.);
        out.number(0.);
    };
    assert_eq!(editor.lay(&packet(2, &[], near)), None, "the layout is of the document before the step");
    assert_eq!(asked(&mut editor, 1, lay_out).1, 1);
}

#[test]
fn a_table_of_thousands_of_cells_stops_asking() {
    let mut block = table("t", 1, 30, 0);
    let Kind::Table(grid) = &mut block.kind else { panic!("a table") };
    grid.rows = (0..50)
        .map(|row| {
            let Kind::Table(mut line) = table(&format!("r{row}"), 1, 30, 30).kind else { panic!("a table") };
            for cell in &mut line.rows[0].cells {
                cell.blocks = vec![paragraph(&format!("{} text", cell.id.0), "a", 0)];
            }
            line.rows.remove(0)
        })
        .collect();
    let mut editor = opened(&Document { blocks: vec![block], direction: Direction::Auto }, &[]).unwrap();
    editor.lay(&packet(3, &[], |_| {})).unwrap();
    assert!(height(&asked(&mut editor, 1, lay_out).0) > 1_000.);
}

#[test]
fn the_sizes_of_deleted_blocks_are_dropped() {
    let blocks = |name: &str| (0..800).map(|at| paragraph(&format!("{name}{at}"), "a", 0)).collect();
    let mut editor = opened(&Document { blocks: blocks("old"), direction: Direction::Auto }, &[]).unwrap();
    asked(&mut editor, 1, lay_out);
    let other = Document { blocks: blocks("new"), direction: Direction::Auto };
    editor.lay(&command(&Command::Open(other), &[])).unwrap();
    asked(&mut editor, 1, without_metrics);
    let has_sizes = |name: &str| editor.sizes.known.contains_key(&Some(id(name)));
    assert!(has_sizes("new7") && !has_sizes("old7"));
}

#[test]
fn new_metrics_have_everything_measured_again() {
    let mut editor = opened(&document("word"), &[]).unwrap();
    let (first, rounds) = asked(&mut editor, 1, lay_out);
    assert!(rounds > 0);
    assert_eq!(asked(&mut editor, 1, lay_out), (first, rounds));
}
