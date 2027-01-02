//! A command in a packet: a byte in the order of `Command`, then its fields.

use super::blocks::{
    ALIGNMENTS, BUTTON_ALIGNMENTS, GROUP_KINDS, MARKERS, MEDIA_KINDS, STYLES, read_blocks, read_color, read_document,
};
use super::bytes::Reader;
use crate::tables::{MOST_COLUMNS, MOST_ROWS};
use crate::{ClipMedia, Command, Field, Movement, QuoteChoice, TableAction, Target, Vertical};

pub(crate) const FIELDS: [Field; 4] = [Field::Text, Field::Language, Field::Author, Field::Title];
pub(crate) const MOVEMENTS: [Movement; 8] = [
    Movement::Left,
    Movement::Right,
    Movement::WordLeft,
    Movement::WordRight,
    Movement::ParagraphBackward,
    Movement::ParagraphForward,
    Movement::DocumentStart,
    Movement::DocumentEnd,
];
pub(crate) const QUOTE_CHOICES: [QuoteChoice; 3] = [QuoteChoice::Quote, QuoteChoice::PullQuote, QuoteChoice::CodeBlock];
pub(crate) const CLIP_MEDIA: [ClipMedia; 2] = [ClipMedia::Withheld, ClipMedia::Allowed];

fn pair(input: &mut Reader) -> Option<(usize, usize)> {
    Some((input.size()?, input.size()?))
}

fn target(input: &mut Reader) -> Option<Target> {
    Some(Target {
        id: input.id()?,
        field: input.choice(&FIELDS)?,
        from: input.size()?,
        to: input.size()?,
        number: input.mark_number()?,
        shown_bold: input.flag()?,
        shown_italic: input.flag()?,
    })
}

fn table_action(input: &mut Reader) -> Option<TableAction> {
    Some(match input.byte()? {
        0 => TableAction::AddRowAbove,
        1 => TableAction::AddRowBelow,
        2 => TableAction::DeleteRows,
        3 => TableAction::AddColumnLeft,
        4 => TableAction::AddColumnRight,
        5 => TableAction::DeleteColumns,
        6 => TableAction::Align(input.choice(&ALIGNMENTS)?),
        7 => TableAction::ToggleBordered,
        8 => TableAction::ToggleCompact,
        _ => return None,
    })
}

pub(crate) fn read_command(input: &mut Reader) -> Option<Command> {
    Some(match input.byte()? {
        0 => Command::Select { anchor: input.size()?, head: input.size()? },
        1 => Command::InsertText(input.text()?),
        2 => Command::InsertNewline,
        3 => Command::Return { leaving_block: input.flag()? },
        4 => Command::DeleteBackward,
        5 => Command::DeleteForward,
        6 => Command::Restyle(input.list(target)?),
        7 => Command::TypeAs(input.mark_number()?),
        8 => Command::SetParagraphStyle(input.choice(&STYLES)?),
        9 => Command::SetList(input.option(|input| input.choice(&MARKERS))?),
        10 => Command::ToggleChecklist(input.id()?),
        11 => Command::Indent,
        12 => Command::Outdent,
        13 => Command::ToggleCollapsed(input.id()?),
        14 => Command::Quote,
        15 => Command::PullQuote,
        16 => Command::CodeBlock,
        17 => Command::SetCodeLanguage(input.text()?),
        18 => Command::InsertMedia { kind: input.choice(&MEDIA_KINDS)?, media_id: input.text()? },
        19 => Command::InsertGroup { kind: input.choice(&GROUP_KINDS)?, media_ids: input.list(Reader::text)? },
        20 => Command::AddToGroup { block: input.id()?, media_ids: input.list(Reader::text)? },
        21 => Command::SetGroupKind { block: input.id()?, kind: input.choice(&GROUP_KINDS)? },
        22 => Command::GroupFromMedia {
            block: input.id()?,
            kind: input.choice(&GROUP_KINDS)?,
            adding: input.list(Reader::text)?,
        },
        23 => Command::SelectTile { block: input.id()?, tile: input.size()? },
        24 => Command::RemoveTile { block: input.id()?, tile: input.size()? },
        25 => Command::ReplaceMedia { block: input.id()?, tile: input.option(Reader::size)?, media_id: input.text()? },
        26 => {
            Command::SetMediaSpoiler { block: input.id()?, tile: input.option(Reader::size)?, spoiler: input.flag()? }
        }
        27 => Command::RemoveMedia(input.id()?),
        28 => Command::InsertButtonRow(input.mark_number()?),
        29 => Command::AppendButton { row: input.id()?, button: input.mark_number()? },
        30 => Command::AlignButtons { row: input.id()?, alignment: input.choice(&BUTTON_ALIGNMENTS)? },
        31 => Command::DeleteButtonRow(input.id()?),
        32 => {
            Command::InsertAtom { number: input.option(Reader::mark_number)?, replacing: input.option(Reader::size)? }
        }
        33 => Command::InsertInlineButton(input.mark_number()?),
        34 => Command::ReplaceAtom { at: input.size()?, number: input.option(Reader::mark_number)? },
        35 => Command::Move { movement: input.choice(&MOVEMENTS)?, extending: input.flag()? },
        36 => Command::DeleteTo { movement: input.choice(&MOVEMENTS)?, forward: input.flag()? },
        37 => Command::Tab { backwards: input.flag()? },
        38 => Command::Vertical(Vertical {
            down: input.flag()?,
            place: input.size()?,
            first_line: input.flag()?,
            last_line: input.flag()?,
            at_edge: input.flag()?,
            extending: input.flag()?,
        }),
        39 => Command::LineKey { forward: input.flag()?, extending: input.flag()?, starts: input.list(Reader::size)? },
        40 => Command::SelectWord { at: input.size()? },
        41 => Command::SelectParagraph { at: input.size()? },
        42 => Command::SelectAll,
        43 => Command::Mark { text: input.text()?, selected: pair(input)? },
        44 => Command::MarkReplacing { text: input.text()?, selected: pair(input)?, replacing: pair(input)? },
        45 => Command::InsertReplacing { text: input.text()?, replacing: pair(input)? },
        46 => Command::Unmark,
        47 => Command::CancelMarked,
        48 => Command::InsertTable {
            rows: input.size().filter(|rows| *rows <= MOST_ROWS)?,
            columns: input.size().filter(|columns| *columns <= MOST_COLUMNS)?,
        },
        49 => Command::InsertRow { above: input.flag()? },
        50 => Command::InsertColumn { left: input.flag()? },
        51 => Command::DeleteRows,
        52 => Command::DeleteColumns,
        53 => Command::SetColumnAlignment(input.choice(&ALIGNMENTS)?),
        54 => Command::SetCellBackground(input.option(read_color)?),
        55 => Command::ToggleTableBordered,
        56 => Command::ToggleTableCompact,
        57 => Command::SelectTable {
            table: input.id()?,
            columns: input.flag()?,
            first: input.size()?,
            last: input.size()?,
        },
        58 => Command::TableMenu(table_action(input)?),
        59 => Command::Cut(input.choice(&CLIP_MEDIA)?),
        60 => Command::Paste { blocks: read_blocks(input)?, present_media: input.list(Reader::text)? },
        61 => Command::PasteText(input.text()?),
        62 => Command::Open(read_document(input)?),
        63 => Command::Undo,
        64 => Command::Redo,
        65 => Command::SetButton { row: input.id()?, index: input.size()?, button: input.option(Reader::mark_number)? },
        66 => Command::EndTyping,
        67 => Command::ClearChosen,
        68 => Command::DeleteUpTo { place: input.size()?, forward: input.flag()? },
        69 => Command::QuoteMenu(input.choice(&QUOTE_CHOICES)?),
        _ => return None,
    })
}
