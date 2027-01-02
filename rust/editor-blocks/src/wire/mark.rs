//! A mark in a packet.

use super::blocks::{read_color, read_runs, write_color, write_runs};
use super::bytes::{Reader, Writer};
use crate::{Atom, Button, ButtonAction, ButtonColor, Mark, NumberOf};

const COLORS: [ButtonColor; 3] = [ButtonColor::Primary, ButtonColor::Danger, ButtonColor::Success];

pub(crate) fn write_mark(out: &mut Writer, mark: &Mark) {
    let flags = [mark.bold, mark.italic, mark.underline, mark.strikethrough, mark.inline_code, mark.spoiler];
    out.byte(flags.iter().rev().fold(0, |all, &flag| all << 1 | u8::from(flag)));
    out.option(mark.font_family.as_deref(), Writer::text);
    out.option(mark.font_size, Writer::number);
    out.option(mark.foreground, write_color);
    out.option(mark.highlight, write_color);
    out.option(mark.link.as_deref(), Writer::text);
    out.option(mark.baseline_offset, Writer::number);
    match &mark.atom {
        None => out.byte(0),
        Some(Atom::Emoji { id, instance, alternative }) => {
            out.byte(1);
            out.text(id);
            out.text(instance);
            out.option(alternative.as_deref(), Writer::text);
        }
        Some(Atom::Formula(source)) => {
            out.byte(2);
            out.text(source);
        }
        Some(Atom::Button(button)) => {
            out.byte(3);
            write_runs(out, &button.label);
            write_action(out, &button.action);
            out.option(button.color, |out, color| out.choice(&COLORS, color));
            out.flag(button.is_link);
        }
    }
}

fn write_action(out: &mut Writer, action: &ButtonAction) {
    match action {
        ButtonAction::Url(url) => {
            out.byte(0);
            out.text(url);
        }
        ButtonAction::CopyText(text) => {
            out.byte(1);
            out.text(text);
        }
        ButtonAction::UserProfile(peer) => {
            out.byte(2);
            out.long(*peer);
        }
        ButtonAction::Disabled => out.byte(3),
        ButtonAction::Unsupported { kind, payload } => {
            out.byte(4);
            out.text(kind);
            out.text(payload);
        }
    }
}

pub(crate) fn read_mark(input: &mut Reader) -> Option<Mark> {
    let flags = input.byte().filter(|flags| *flags < 64)?;
    let has = |bit: u8| flags & 1 << bit != 0;
    Some(Mark {
        bold: has(0),
        italic: has(1),
        underline: has(2),
        strikethrough: has(3),
        inline_code: has(4),
        spoiler: has(5),
        font_family: input.option(Reader::text)?,
        font_size: input.option(Reader::number)?,
        foreground: input.option(read_color)?,
        highlight: input.option(read_color)?,
        link: input.option(Reader::text)?,
        baseline_offset: input.option(Reader::number)?,
        atom: match input.byte()? {
            0 => None,
            1 => Some(Atom::Emoji {
                id: input.text()?,
                instance: input.text()?,
                alternative: input.option(Reader::text)?,
            }),
            2 => Some(Atom::Formula(input.text()?)),
            3 => Some(Atom::Button(Box::new(Button {
                label: read_runs(input)?,
                action: read_action(input)?,
                color: input.option(|input| input.choice(&COLORS))?,
                is_link: input.flag()?,
            }))),
            _ => return None,
        },
    })
}

fn read_action(input: &mut Reader) -> Option<ButtonAction> {
    Some(match input.byte()? {
        0 => ButtonAction::Url(input.text()?),
        1 => ButtonAction::CopyText(input.text()?),
        2 => ButtonAction::UserProfile(input.long()?),
        3 => ButtonAction::Disabled,
        4 => ButtonAction::Unsupported { kind: input.text()?, payload: input.text()? },
        _ => return None,
    })
}

/// The list of marks at the head of a packet. A button's label names marks listed before the button.
pub(crate) fn read_marks(input: &mut Reader, marks: &mut impl NumberOf) -> Option<()> {
    for _ in 0..input.count()? {
        let mark = read_mark(input)?;
        let number = marks.number_of(&mark);
        input.numbers.push(number);
    }
    Some(())
}
