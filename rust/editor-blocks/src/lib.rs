//! The document of the block editor and the places in it. Every position counts UTF-16 units over the
//! whole document, as `nodeStart`, `textStart` and `textLength` of the Swift editor do.
#![forbid(unsafe_code)]

mod answer;
pub mod button_row;
mod clipboard;
mod compose;
mod diff;
mod editor;
mod format;
mod keys;
pub mod layout;
mod marks;
mod media;
mod model;
mod navigate;
mod places;
mod positions;
mod repair;
mod runs;
mod tables;
mod tracked;
mod tree;
mod typing;
mod wire;

pub use answer::{Answer, Changes};
pub use clipboard::{Clip, ClipMedia};
pub use diff::Edit;
pub use editor::{Command, Editor, QuoteChoice};
pub use format::Target;
pub use marks::{Atom, Button, ButtonAction, ButtonColor, Mark, Marks, MeaningOf, NumberOf};
pub use navigate::{Movement, Offer, Vertical};
pub use tables::{TableAction, TableColumns, TableSelection};
pub use wire::{BlockEditor, OPENING, read_opening, write_opening};

pub use loom_runtime::controls::numbers::{Attribute, EmptyTexts, Numbers};
pub use model::{
    Alignment, Block, BlockId, ButtonAlignment, Cell, Color, Direction, Document, Group, GroupKind, Kind, List, Marker,
    Media, MediaKind, Paragraph, ParagraphFormat, Row, Run, Style, Table, VerticalAlignment,
};
pub use places::BlockPlacement;
pub use positions::{Field, Region, length};
