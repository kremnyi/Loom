//! Every command, written as an app writes it.

use super::super::blocks::{
    ALIGNMENTS, BUTTON_ALIGNMENTS, GROUP_KINDS, MARKERS, MEDIA_KINDS, STYLES, write_blocks, write_color, write_document,
};
use super::super::bytes::{Reader, Writer};
use super::super::commands::{CLIP_MEDIA, FIELDS, MOVEMENTS, QUOTE_CHOICES, read_command};
use super::{every_block, id};
use crate::{
    Alignment, ButtonAlignment, ClipMedia, Color, Command, Direction, Document, Field, GroupKind, Marker, MediaKind,
    Movement, QuoteChoice, Style, TableAction, Target, Vertical,
};

fn pair(out: &mut Writer, (first, second): (usize, usize)) {
    out.size(first);
    out.size(second);
}

fn strings(out: &mut Writer, items: &[String]) {
    out.list(items, |out, item| out.text(item));
}

fn tag(command: &Command) -> u8 {
    match command {
        Command::Select { .. } => 0,
        Command::InsertText(_) => 1,
        Command::InsertNewline => 2,
        Command::Return { .. } => 3,
        Command::DeleteBackward => 4,
        Command::DeleteForward => 5,
        Command::Restyle(_) => 6,
        Command::TypeAs(_) => 7,
        Command::SetParagraphStyle(_) => 8,
        Command::SetList(_) => 9,
        Command::ToggleChecklist(_) => 10,
        Command::Indent => 11,
        Command::Outdent => 12,
        Command::ToggleCollapsed(_) => 13,
        Command::Quote => 14,
        Command::PullQuote => 15,
        Command::CodeBlock => 16,
        Command::SetCodeLanguage(_) => 17,
        Command::InsertMedia { .. } => 18,
        Command::InsertGroup { .. } => 19,
        Command::AddToGroup { .. } => 20,
        Command::SetGroupKind { .. } => 21,
        Command::GroupFromMedia { .. } => 22,
        Command::SelectTile { .. } => 23,
        Command::RemoveTile { .. } => 24,
        Command::ReplaceMedia { .. } => 25,
        Command::SetMediaSpoiler { .. } => 26,
        Command::RemoveMedia(_) => 27,
        Command::InsertButtonRow(_) => 28,
        Command::AppendButton { .. } => 29,
        Command::AlignButtons { .. } => 30,
        Command::DeleteButtonRow(_) => 31,
        Command::InsertAtom { .. } => 32,
        Command::InsertInlineButton(_) => 33,
        Command::ReplaceAtom { .. } => 34,
        Command::Move { .. } => 35,
        Command::DeleteTo { .. } => 36,
        Command::Tab { .. } => 37,
        Command::Vertical(_) => 38,
        Command::LineKey { .. } => 39,
        Command::SelectWord { .. } => 40,
        Command::SelectParagraph { .. } => 41,
        Command::SelectAll => 42,
        Command::Mark { .. } => 43,
        Command::MarkReplacing { .. } => 44,
        Command::InsertReplacing { .. } => 45,
        Command::Unmark => 46,
        Command::CancelMarked => 47,
        Command::InsertTable { .. } => 48,
        Command::InsertRow { .. } => 49,
        Command::InsertColumn { .. } => 50,
        Command::DeleteRows => 51,
        Command::DeleteColumns => 52,
        Command::SetColumnAlignment(_) => 53,
        Command::SetCellBackground(_) => 54,
        Command::ToggleTableBordered => 55,
        Command::ToggleTableCompact => 56,
        Command::SelectTable { .. } => 57,
        Command::TableMenu(_) => 58,
        Command::Cut(_) => 59,
        Command::Paste { .. } => 60,
        Command::PasteText(_) => 61,
        Command::Open(_) => 62,
        Command::Undo => 63,
        Command::Redo => 64,
        Command::SetButton { .. } => 65,
        Command::EndTyping => 66,
        Command::ClearChosen => 67,
        Command::DeleteUpTo { .. } => 68,
        Command::QuoteMenu(_) => 69,
    }
}

/// A command whose numbers are places in the packet's list of marks.
pub(super) fn write_command(out: &mut Writer, command: &Command) {
    out.byte(tag(command));
    match command {
        Command::Select { anchor, head } => pair(out, (*anchor, *head)),
        Command::InsertText(text) | Command::SetCodeLanguage(text) | Command::PasteText(text) => out.text(text),
        Command::Return { leaving_block } => out.flag(*leaving_block),
        Command::Restyle(targets) => out.list(targets, |out, target| {
            out.id(&target.id);
            out.choice(&FIELDS, target.field);
            pair(out, (target.from, target.to));
            out.word(target.number);
            out.flag(target.shown_bold);
            out.flag(target.shown_italic);
        }),
        Command::TypeAs(number) | Command::InsertButtonRow(number) | Command::InsertInlineButton(number) => {
            out.word(*number)
        }
        Command::SetParagraphStyle(style) => out.choice(&STYLES, *style),
        Command::SetList(marker) => out.option(*marker, |out, marker| out.choice(&MARKERS, marker)),
        Command::ToggleChecklist(block)
        | Command::ToggleCollapsed(block)
        | Command::RemoveMedia(block)
        | Command::DeleteButtonRow(block) => out.id(block),
        Command::InsertMedia { kind, media_id } => {
            out.choice(&MEDIA_KINDS, *kind);
            out.text(media_id);
        }
        Command::InsertGroup { kind, media_ids } => {
            out.choice(&GROUP_KINDS, *kind);
            strings(out, media_ids);
        }
        Command::AddToGroup { block, media_ids } => {
            out.id(block);
            strings(out, media_ids);
        }
        Command::SetGroupKind { block, kind } => {
            out.id(block);
            out.choice(&GROUP_KINDS, *kind);
        }
        Command::GroupFromMedia { block, kind, adding } => {
            out.id(block);
            out.choice(&GROUP_KINDS, *kind);
            strings(out, adding);
        }
        Command::SelectTile { block, tile } | Command::RemoveTile { block, tile } => {
            out.id(block);
            out.size(*tile);
        }
        Command::ReplaceMedia { block, tile, media_id } => {
            out.id(block);
            out.option(*tile, Writer::size);
            out.text(media_id);
        }
        Command::SetMediaSpoiler { block, tile, spoiler } => {
            out.id(block);
            out.option(*tile, Writer::size);
            out.flag(*spoiler);
        }
        Command::SetButton { row, index, button } => {
            out.id(row);
            out.size(*index);
            out.option(*button, Writer::word);
        }
        Command::AppendButton { row, button } => {
            out.id(row);
            out.word(*button);
        }
        Command::AlignButtons { row, alignment } => {
            out.id(row);
            out.choice(&BUTTON_ALIGNMENTS, *alignment);
        }
        Command::InsertAtom { number, replacing } => {
            out.option(*number, Writer::word);
            out.option(*replacing, Writer::size);
        }
        Command::ReplaceAtom { at, number } => {
            out.size(*at);
            out.option(*number, Writer::word);
        }
        Command::Move { movement, extending } => {
            out.choice(&MOVEMENTS, *movement);
            out.flag(*extending);
        }
        Command::DeleteTo { movement, forward } => {
            out.choice(&MOVEMENTS, *movement);
            out.flag(*forward);
        }
        Command::DeleteUpTo { place, forward } => {
            out.size(*place);
            out.flag(*forward);
        }
        Command::Tab { backwards } => out.flag(*backwards),
        Command::QuoteMenu(choice) => out.choice(&QUOTE_CHOICES, *choice),
        Command::Vertical(key) => {
            out.flag(key.down);
            out.size(key.place);
            [key.first_line, key.last_line, key.at_edge, key.extending].iter().for_each(|&flag| out.flag(flag));
        }
        Command::LineKey { forward, extending, starts } => {
            out.flag(*forward);
            out.flag(*extending);
            out.list(starts, |out, start| out.size(*start));
        }
        Command::SelectWord { at } | Command::SelectParagraph { at } => out.size(*at),
        Command::Mark { text, selected } => {
            out.text(text);
            pair(out, *selected);
        }
        Command::MarkReplacing { text, selected, replacing } => {
            out.text(text);
            pair(out, *selected);
            pair(out, *replacing);
        }
        Command::InsertReplacing { text, replacing } => {
            out.text(text);
            pair(out, *replacing);
        }
        Command::InsertTable { rows, columns } => pair(out, (*rows, *columns)),
        Command::InsertRow { above } => out.flag(*above),
        Command::InsertColumn { left } => out.flag(*left),
        Command::SetColumnAlignment(alignment) => out.choice(&ALIGNMENTS, *alignment),
        Command::SetCellBackground(color) => out.option(*color, write_color),
        Command::SelectTable { table, columns, first, last } => {
            out.id(table);
            out.flag(*columns);
            pair(out, (*first, *last));
        }
        Command::TableMenu(action) => write_action(out, *action),
        Command::Cut(media) => out.choice(&CLIP_MEDIA, *media),
        Command::Paste { blocks, present_media } => {
            write_blocks(out, blocks);
            strings(out, present_media);
        }
        Command::Open(document) => write_document(out, document),
        Command::InsertNewline
        | Command::DeleteBackward
        | Command::DeleteForward
        | Command::Indent
        | Command::Outdent
        | Command::Quote
        | Command::PullQuote
        | Command::CodeBlock
        | Command::SelectAll
        | Command::Unmark
        | Command::CancelMarked
        | Command::DeleteRows
        | Command::DeleteColumns
        | Command::ToggleTableBordered
        | Command::ToggleTableCompact
        | Command::Undo
        | Command::Redo
        | Command::EndTyping
        | Command::ClearChosen => {}
    }
}

fn write_action(out: &mut Writer, action: TableAction) {
    out.byte(match action {
        TableAction::AddRowAbove => 0,
        TableAction::AddRowBelow => 1,
        TableAction::DeleteRows => 2,
        TableAction::AddColumnLeft => 3,
        TableAction::AddColumnRight => 4,
        TableAction::DeleteColumns => 5,
        TableAction::Align(_) => 6,
        TableAction::ToggleBordered => 7,
        TableAction::ToggleCompact => 8,
    });
    if let TableAction::Align(alignment) = action {
        out.choice(&ALIGNMENTS, alignment);
    }
}

/// Every command, with numbers 1 and 2 and blocks of `every_block`.
pub(super) fn every_command() -> Vec<Command> {
    let text = || "text 🙂".to_owned();
    let media = || vec!["a".to_owned(), "b".to_owned()];
    let (movement, extending) = (Movement::DocumentEnd, true);
    let target =
        Target { id: id("b0"), field: Field::Text, from: 1, to: 4, number: 2, shown_bold: true, shown_italic: false };
    let key = Vertical { down: true, place: 3, first_line: false, last_line: true, at_edge: false, extending };
    let color = Color { red: 0.1, green: 0.2, blue: 0.3, alpha: 0.4 };
    let document = Document { blocks: every_block(), direction: Direction::LeftToRight };
    let mut commands = vec![
        Command::Select { anchor: 2, head: 9 },
        Command::InsertText(text()),
        Command::InsertNewline,
        Command::Return { leaving_block: true },
        Command::DeleteBackward,
        Command::DeleteForward,
        Command::Restyle(vec![target]),
        Command::TypeAs(1),
        Command::SetParagraphStyle(Style::Caption),
        Command::SetList(Some(Marker::Ordered)),
        Command::SetList(None),
        Command::ToggleChecklist(id("b0")),
        Command::Indent,
        Command::Outdent,
        Command::ToggleCollapsed(id("b4")),
        Command::Quote,
        Command::PullQuote,
        Command::CodeBlock,
        Command::SetCodeLanguage(text()),
        Command::InsertMedia { kind: MediaKind::Map, media_id: text() },
        Command::InsertGroup { kind: GroupKind::Collage, media_ids: media() },
        Command::AddToGroup { block: id("b8"), media_ids: media() },
        Command::SetGroupKind { block: id("b8"), kind: GroupKind::Collage },
        Command::GroupFromMedia { block: id("b7"), kind: GroupKind::Slideshow, adding: media() },
        Command::SelectTile { block: id("b8"), tile: 1 },
        Command::RemoveTile { block: id("b8"), tile: 7 },
        Command::ReplaceMedia { block: id("b8"), tile: Some(0), media_id: text() },
        Command::SetMediaSpoiler { block: id("b7"), tile: None, spoiler: true },
        Command::RemoveMedia(id("b7")),
        Command::InsertButtonRow(1),
        Command::AppendButton { row: id("b6"), button: 2 },
        Command::AlignButtons { row: id("b6"), alignment: ButtonAlignment::Right },
        Command::DeleteButtonRow(id("b6")),
        Command::SetButton { row: id("b6"), index: 1, button: Some(2) },
        Command::SetButton { row: id("b6"), index: 0, button: None },
        Command::EndTyping,
        Command::ClearChosen,
        Command::DeleteUpTo { place: 5, forward: true },
        Command::QuoteMenu(QuoteChoice::CodeBlock),
        Command::InsertAtom { number: Some(1), replacing: Some(2) },
        Command::InsertInlineButton(2),
        Command::ReplaceAtom { at: 3, number: None },
        Command::Move { movement, extending },
        Command::DeleteTo { movement: Movement::WordLeft, forward: false },
        Command::Tab { backwards: true },
        Command::Vertical(key),
        Command::LineKey { forward: true, extending, starts: vec![0, 5, 9] },
        Command::SelectWord { at: 4 },
        Command::SelectParagraph { at: 4 },
        Command::SelectAll,
        Command::Mark { text: text(), selected: (1, 2) },
        Command::MarkReplacing { text: text(), selected: (0, 1), replacing: (2, 3) },
        Command::InsertReplacing { text: text(), replacing: (1, 1) },
        Command::Unmark,
        Command::CancelMarked,
        Command::InsertTable { rows: 2, columns: 3 },
        Command::InsertRow { above: true },
        Command::InsertColumn { left: false },
        Command::DeleteRows,
        Command::DeleteColumns,
        Command::SetColumnAlignment(Alignment::Center),
        Command::SetCellBackground(Some(color)),
        Command::ToggleTableBordered,
        Command::ToggleTableCompact,
        Command::SelectTable { table: id("b1"), columns: true, first: 0, last: 9 },
        Command::Cut(ClipMedia::Allowed),
        Command::Paste { blocks: every_block(), present_media: media() },
        Command::PasteText(text()),
        Command::Open(document),
        Command::Undo,
        Command::Redo,
    ];
    let actions = [
        TableAction::AddRowAbove,
        TableAction::AddRowBelow,
        TableAction::DeleteRows,
        TableAction::AddColumnLeft,
        TableAction::AddColumnRight,
        TableAction::DeleteColumns,
        TableAction::Align(Alignment::Right),
        TableAction::ToggleBordered,
        TableAction::ToggleCompact,
    ];
    commands.extend(actions.map(Command::TableMenu));
    commands
}

fn read(bytes: &[u8]) -> Option<Command> {
    let mut input = Reader::new(bytes);
    input.numbers = vec![0, 1, 2];
    read_command(&mut input).and_then(|command| input.end(command))
}

#[test]
fn every_command_comes_back_as_written() {
    for command in every_command() {
        let mut out = Writer::default();
        write_command(&mut out, &command);
        assert_eq!(read(&out.0), Some(command.clone()));
        for length in 0..out.0.len() {
            assert_eq!(read(&out.0[..length]), None, "{command:?} cut at {length}");
        }
        out.byte(0);
        assert_eq!(read(&out.0), None, "{command:?} with a byte too many");
    }
}

#[test]
fn numbers_not_listed_and_sizes_too_large_are_refused() {
    for command in [
        Command::TypeAs(3),
        Command::InsertTable { rows: 201, columns: 2 },
        Command::InsertTable { rows: 2, columns: 51 },
    ] {
        let mut out = Writer::default();
        write_command(&mut out, &command);
        assert_eq!(read(&out.0), None, "{command:?}");
    }
    assert_eq!(read(&[200]), None);
    assert_eq!(read(&[69, 3]), None);
}
