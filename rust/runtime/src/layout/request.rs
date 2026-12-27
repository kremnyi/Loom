use super::box_model::Size;
use super::page::PageLayout;
use super::tree::{Kind, Point, bit};
use super::window::{furthest, position, starts_right};
use crate::model::{Frame, Value};
use crate::values::{Result, Values};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Nearest,
    Start,
    Center,
    End,
}

impl Anchor {
    pub fn named(name: &str) -> Self {
        match name {
            "top" | "leading" | "start" => Self::Start,
            "center" => Self::Center,
            "bottom" | "trailing" | "end" => Self::End,
            _ => Self::Nearest,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Anchor(Anchor, f64),
    Reveal(f64),
    Offset(f64),
    By(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollRequest {
    pub id: String,
    pub aim: Aim,
    pub animated: bool,
}

impl ScrollRequest {
    pub fn read(values: Values<'_>, function: &str, args: &[Value]) -> Result<Option<Self>> {
        let Some(&Value::String(id)) = args.first() else {
            return Ok(None);
        };
        let finite = |at: usize| {
            let number = args.get(at).and_then(|&v| values.double(v));
            number.filter(|n| n.is_finite())
        };
        let (aim, flag) = match function {
            "scroll.to" => {
                let anchor = match args.get(1) {
                    Some(&Value::String(name)) => Anchor::named(values.string(name)?),
                    _ => Anchor::Nearest,
                };
                (Aim::Anchor(anchor, finite(3).unwrap_or(0.0)), 2)
            }
            "scroll.reveal" => (Aim::Reveal(finite(1).unwrap_or(0.0)), 2),
            "scroll.by" | "scroll.toOffset" => {
                let Some(number) = finite(1) else { return Ok(None) };
                let by = function == "scroll.by";
                (if by { Aim::By(number) } else { Aim::Offset(number) }, 2)
            }
            _ => return Ok(None),
        };
        Ok(Some(Self {
            id: values.string(id)?.to_owned(),
            aim,
            animated: args.get(flag).map_or(Ok(true), |&v| values.truth(v))?,
        }))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub viewport: Frame,
    pub offset: Point,
    pub size: Size,
    pub insets: [f64; 2],
}

pub fn row_offset(row: Frame, seen: Seen, gap: f64) -> Option<f64> {
    let [top, bottom] = seen.insets;
    let end = seen.viewport.y + seen.viewport.height - bottom;
    if row.y >= seen.viewport.y + top && row.y + row.height <= end {
        return None;
    }
    Some(row.y - seen.viewport.y + seen.offset.y - top - gap)
}

pub fn element_offset(
    e: Frame,
    seen: Seen,
    across: bool,
    mirrored: bool,
    anchor: Anchor,
    offset: f64,
) -> Option<f64> {
    let [top, bottom] = seen.insets;
    let (start, length, visible, current) = if across {
        (e.x - seen.viewport.x + seen.offset.x, e.width, seen.size.width, seen.offset.x)
    } else {
        let start = e.y - seen.viewport.y + seen.offset.y - top;
        (start, e.height, seen.size.height - top - bottom, seen.offset.y)
    };
    let end = start + length - visible;
    let target = match anchor {
        Anchor::Start => if mirrored { end } else { start },
        Anchor::Center => start - (visible - length) / 2.0,
        Anchor::End => if mirrored { start } else { end },
        Anchor::Nearest if mirrored && length > visible => end,
        Anchor::Nearest if start < current => start,
        Anchor::Nearest if start + length > current + visible => start.min(end),
        Anchor::Nearest => return None,
    };
    Some(target + if mirrored { -offset } else { offset })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Destination {
    pub scroll: u32,
    pub offset: f64,
    pub sticks_to_bottom: bool,
}

impl PageLayout {
    pub(crate) fn frame_in_page(&self, e: u32) -> Frame {
        let tree = &self.layout.tree;
        let mut rect = tree.n(e).frame;
        let mut host = tree.host(e);
        while let Some(h) = host {
            let (frame, offset) = (tree.n(h).frame, tree.offset(h));
            rect.x += frame.x - offset.x;
            rect.y += frame.y - offset.y;
            host = tree.host(h);
        }
        rect
    }

    fn seen(&self, scroll: u32) -> Seen {
        let tree = &self.layout.tree;
        let frame = tree.n(scroll).frame;
        Seen {
            viewport: self.frame_in_page(scroll),
            offset: tree.offset(scroll),
            size: Size { width: frame.width, height: frame.height },
            insets: tree.scroll(scroll).map_or([0.0; 2], |s| [s.inset_top, s.inset_bottom]),
        }
    }

    fn from_leading(&self, scroll: u32, offset: f64) -> f64 {
        let tree = &self.layout.tree;
        if starts_right(tree, scroll) && !tree.is_pager(scroll) {
            furthest(tree, scroll) - offset
        } else {
            offset
        }
    }

    fn nearest(&self, e: u32, across: bool) -> Option<u32> {
        let tree = &self.layout.tree;
        let mut host = tree.host(e);
        while let Some(h) = host {
            let kind = tree.n(h).kind;
            if kind == Kind::Scroll || across && kind == Kind::HScroll {
                return Some(h);
            }
            host = tree.host(h);
        }
        None
    }

    pub fn destination(&self, aim: Aim, e: u32, goal: Option<f64>) -> Option<Destination> {
        let tree = &self.layout.tree;
        let kind = tree.n(e).kind;
        let scrolls = matches!(kind, Kind::Scroll | Kind::HScroll);
        let to = |scroll, offset| Destination { scroll, offset, sticks_to_bottom: false };
        match aim {
            Aim::Offset(offset) => scrolls.then(|| to(e, self.from_leading(e, offset))),
            Aim::By(distance) => scrolls.then(|| {
                let current = self.from_leading(e, goal.unwrap_or_else(|| position(tree, e)));
                to(e, self.from_leading(e, current + distance))
            }),
            Aim::Anchor(anchor, _) if scrolls => {
                let ends = anchor == Anchor::End;
                let offset = if ends { furthest(tree, e) } else { 0.0 };
                Some(Destination {
                    scroll: e,
                    offset: self.from_leading(e, offset),
                    sticks_to_bottom: ends && kind == Kind::Scroll,
                })
            }
            Aim::Anchor(anchor, offset) => {
                let scroll = self.nearest(e, true)?;
                let across = tree.n(scroll).kind == Kind::HScroll;
                let mirrored = across && tree.n(scroll).has(bit::RTL) && !tree.is_pager(scroll);
                let (frame, seen) = (self.frame_in_page(e), self.seen(scroll));
                let offset = element_offset(frame, seen, across, mirrored, anchor, offset)?;
                Some(to(scroll, offset))
            }
            Aim::Reveal(gap) => {
                let scroll = self.nearest(e, false)?;
                let offset = row_offset(self.frame_in_page(e), self.seen(scroll), gap)?;
                Some(to(scroll, offset))
            }
        }
    }
}
