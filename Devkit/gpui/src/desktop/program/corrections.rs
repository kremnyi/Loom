use super::{Input, Page, input::{Reader, point}, system};
use super::super::window;
use loom_bridge::{InstanceId, Misspelled, commands::typing, edit_menu::{Correction, EditCommand, EditOffer}, with_page};

pub(super) struct Correcting {
    page: u64,
    field: InstanceId,
    found: Misspelled,
    awaits: Option<[f64; 2]>,
}

impl Page {
    pub(super) fn open_correction(&self, at: [f64; 2], is_pointed: bool) -> bool {
        let offset = if is_pointed {
            let [x, y] = point(at);
            self.editor(&[x, y, Input::Null]).and_then(|answer| Reader(&answer).count()).map(|count| count as usize)
        } else {
            Some(self.0.hands.selected.get()[1] as usize)
        };
        let Some(found) = offset.and_then(|offset| system::misspelled(self.0.id, self.0.view.get().is_capturing, offset)) else { return false };
        self.changed();
        let Some((field, _)) = self.with(|page| page.menu_field(None)).flatten() else { return false };
        let Some(offer) = self.correction_offer(&found, None) else { return false };
        let Some((host, _)) = self.menu_host(at) else { return false };
        self.show_menu(at, offer, None);
        host.0.hands.correcting.replace(Some(Correcting { page: self.0.id, field, found, awaits: Some(at) }));
        window::loom_host_wake(1. / 60.);
        true
    }

    fn correction_offer(&self, found: &Misspelled, guesses: Option<Vec<String>>) -> Option<EditOffer> {
        let waits = guesses.is_none();
        let correction = Correction { range: found.range.clone(), word: found.word.clone(), guesses: guesses.unwrap_or_default() };
        let mut offer = with_page(self.0.id, |page| page.field_offer(None, Some(correction)).ok()).flatten()?;
        offer.correction.as_ref()?;
        if waits {
            offer.commands.iter_mut().for_each(|offered| offered.enabled = false);
        }
        Some(offer)
    }

    fn corrected(&self, asked: &Correcting) -> Option<Self> {
        let page = self.typist().filter(|page| page.0.id == asked.page)?;
        let Misspelled { range, word, .. } = &asked.found;
        let stands = page.with(|page| {
            page.menu_field(None).is_some_and(|(field, _)| field == asked.field) && !page.types_private()
                && page.field_edit().is_some_and(|edit| edit.text().encode_utf16().skip(range.start).take(range.len()).eq(word.encode_utf16()))
        });
        (stands == Some(true)).then_some(page)
    }

    pub(super) fn follow_correction(&self) {
        let Some(mut asked) = self.0.hands.correcting.take() else { return };
        let Some(at) = asked.awaits else {
            self.0.hands.correcting.replace(Some(asked));
            return;
        };
        let waiting = with_page(self.0.id, |page| {
            page.edit_menus().open().is_some_and(|menu| {
                !menu.is_ready() && menu.correction.as_ref().is_some_and(|correction| correction.range == asked.found.range && correction.word == asked.found.word)
            })
        });
        if waiting != Some(true) {
            return;
        }
        let Some(page) = self.corrected(&asked) else { return self.close_edits() };
        let Some(guesses) = asked.found.guesses() else {
            self.0.hands.correcting.replace(Some(asked));
            return window::loom_host_wake(1. / 60.);
        };
        let Some(offer) = page.correction_offer(&asked.found, Some(guesses)) else { return self.close_edits() };
        asked.awaits = None;
        page.show_menu(at, offer, None);
        self.0.hands.correcting.replace(Some(asked));
    }

    pub(super) fn correct(&self, command: EditCommand) {
        let Some(asked) = self.0.hands.correcting.take() else { return };
        let Some(page) = self.corrected(&asked) else { return };
        let Misspelled { range, word, .. } = &asked.found;
        match command {
            EditCommand::Guess(guess) => page.type_row(&[Input::Int(typing::TEXT), Input::Text(&guess), Input::Int(range.start as i64), Input::Int(range.end as i64)]),
            EditCommand::IgnoreSpelling => system::accept(word, false),
            EditCommand::LearnSpelling => system::accept(word, true),
            _ => return,
        }
        page.changed();
    }
}
