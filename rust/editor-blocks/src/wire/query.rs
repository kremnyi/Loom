//! Questions to the editor that take no step: what a copy holds, what a format would change, the whole
//! document, and what is at a point of the layout.

use loom_runtime::controls::Point;

use super::BlockEditor;
use super::blocks::write_blocks;
use super::bytes::{Reader, Writer};
use super::commands::{CLIP_MEDIA, FIELDS};
use super::layout::{DONE, write_frame, write_questions};
use super::opening::write_opening;
use crate::Offer;

const OFFERS: [Offer; 6] =
    [Offer::Copy, Offer::Undo, Offer::Redo, Offer::SelectAll, Offer::ButtonRow, Offer::InlineButton];

fn point(input: &mut Reader) -> Option<Point> {
    Some(Point { x: input.number()?, y: input.number()? })
}

impl BlockEditor {
    /// An answer is `DONE` and what was asked, or the sizes it needs first.
    pub(super) fn query(&mut self, input: &mut Reader) -> Option<Vec<u8>> {
        let mut out = Writer::default();
        out.byte(DONE);
        let kind = input.byte()?;
        match kind {
            0 => {
                let media = input.choice(&CLIP_MEDIA)?;
                input.end(())?;
                out.option(self.editor.copy(media), |out, clip| {
                    out.text(&clip.text);
                    write_blocks(out, &clip.blocks);
                });
            }
            1 => {
                input.end(())?;
                out.list(&self.editor.selection_targets(), |out, target| {
                    out.id(&target.id);
                    out.choice(&FIELDS, target.field);
                    out.size(target.from);
                    out.size(target.to);
                    out.word(target.number);
                    out.flag(target.shown_bold);
                    out.flag(target.shown_italic);
                });
            }
            2 => {
                let offer = input.choice(&OFFERS)?;
                input.end(())?;
                out.flag(self.editor.allows(offer));
            }
            13 => {
                input.end(())?;
                out.0.extend(write_opening(&self.marks, self.editor.document())?);
            }
            _ => return self.geometry(kind, input, out),
        }
        Some(out.0)
    }

    /// Only of a layout that is of the document as it is now.
    fn geometry(&mut self, kind: u8, input: &mut Reader, mut out: Writer) -> Option<Vec<u8>> {
        if !self.laid {
            return None;
        }
        match kind {
            3 => {
                let point = point(input)?;
                input.end(())?;
                let mut asker = self.sizes.asker();
                let position = self.layout.closest_position(self.editor.document(), point, &mut asker);
                if !asker.questions.is_empty() {
                    return Some(write_questions(&asker.questions));
                }
                out.size(position);
            }
            4 => {
                let point = point(input)?;
                input.end(())?;
                out.option(self.layout.button_at(point), |out, (first, second)| {
                    out.size(first);
                    out.size(second);
                });
            }
            5 => {
                let point = point(input)?;
                input.end(())?;
                out.option(self.layout.menu_button_at(point), Writer::size);
            }
            6 => {
                let point = point(input)?;
                input.end(())?;
                let found = self.layout.table_handle_at(point, self.metrics.as_ref()?);
                out.option(found, |out, (table, columns, index)| {
                    out.size(table);
                    out.flag(columns);
                    out.size(index);
                });
            }
            7 => {
                let (top, bottom) = (input.number()?, input.number()?);
                input.end(())?;
                let visible = self.layout.visible(top, bottom);
                out.size(visible.start);
                out.size(visible.end);
            }
            8 => {
                let position = input.size()?;
                input.end(())?;
                out.option(self.layout.box_at(self.editor.document(), position), |out, (first, second)| {
                    out.size(first);
                    out.size(second);
                });
            }
            9 => {
                input.end(())?;
                let cells = self.editor.table_selection().map(|selection| self.layout.selected_cells(selection));
                out.list(&cells.unwrap_or_default(), |out, cell| write_frame(out, *cell));
            }
            10 => {
                let (id, height) = (input.id()?, input.number()?);
                input.end(())?;
                let changed = self.layout.set_media_height(&id, height);
                self.laid &= !changed;
                out.flag(changed);
            }
            11 => {
                let (id, column) = (input.id()?, input.size()?);
                input.end(())?;
                out.flag(self.layout.reveal(&id, column));
            }
            12 => {
                let (id, x, y) = (input.id()?, input.number()?, input.number()?);
                input.end(())?;
                out.flag(self.layout.wheel(&id, x, y));
            }
            _ => return None,
        }
        Some(out.0)
    }
}
