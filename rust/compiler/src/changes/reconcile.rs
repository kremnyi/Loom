//! What the app asks about all its changed screens at once: which of them have to follow an update, following it, and
//! what is known about them. A screen that the app says nothing about is left alone.

use super::{
    edit::{CHANGED, Edit},
    policy::{Outcome, SOURCE_UNAVAILABLE},
    record::{OverrideRecord, State, object},
    storage::Folder,
    waiting::Step,
};
use crate::{
    Record, Value, json,
    service::{Ask, on_deep_stack},
};

/// The app answers 1 with how it sees a screen, 2 with the new source of a screen and 3 with the problem of a merged
/// text. The last byte of 2 is 1 when the app has the screen, and that of 3 when the text may be shown.
struct App<'a> {
    config: &'a Record,
    ask: Ask<'a>,
}

fn text(text: &str) -> Value {
    Value::string(text)
}

/// Whether somebody has to make the change again and wasn't asked to yet.
fn is_due(record: &OverrideRecord) -> bool {
    record.state == State::Pending && record.redo_requested.is_none() && record.reason != SOURCE_UNAVAILABLE
}

/// The report of a change beside the base that its screen has now.
fn beside_base(mut report: Record, id: &str, folder: &Folder) -> Record {
    if let Some(base) = folder.current_base(id) {
        report.set("baseNow", base.json());
    }
    report
}

impl App<'_> {
    /// The folder of changes as the app sees it for one screen now.
    fn folder(&self, id: &str) -> Option<Folder> {
        let answer = json::read(&(self.ask)(1, id.into())?, 16, 2, true)?;
        let Some(locked @ Value::Bool(_)) = answer.as_record()?.get("locked") else { return None };
        let mut fields = self.config.clone();
        fields.set("locked", locked.clone());
        fields.set("base", answer.as_record()?.get("base").cloned().unwrap_or_default());
        Some(Edit { fields: &fields }.folder())
    }

    fn said(&self, kind: u32, about: &str) -> Option<(String, bool)> {
        let mut answer = (self.ask)(kind, about.into())?;
        let is_so = answer.pop()? == 1;
        Some((String::from_utf8(answer).ok()?, is_so))
    }

    /// Follows the running screen. A merged text is written only while the app shows the screen it was merged with.
    fn follow(&self, id: &str, folder: &Folder) -> Outcome {
        let source = folder.needs_work(id).then(|| self.said(2, id)).flatten();
        let (base, has_screen) = source.as_ref().map_or((None, false), |(base, is_so)| (Some(base.as_str()), *is_so));
        let merged = match folder.follow(id, base, has_screen) {
            Step::Done(outcome) => return outcome,
            Step::Check(merged) => merged,
        };
        let checked = self.said(3, &merged);
        let is_same = |now: &Folder| {
            let (now, then) = (now.current_base(id), folder.current_base(id));
            now.zip(then).is_some_and(|(now, then)| now.is_same_screen(&then))
        };
        let now = self.folder(id).filter(is_same);
        let changed = Outcome::Skipped(CHANGED.into());
        let (Some((problem, is_fine)), Some(now)) = (checked, now) else { return changed };
        match now.follow(id, base, has_screen) {
            Step::Done(outcome) => outcome,
            Step::Check(again) if again == merged => {
                now.settle(id, &merged, base.unwrap_or_default(), (!is_fine).then_some(&problem))
            }
            Step::Check(_) => changed,
        }
    }

    fn answer(&self) -> Option<Record> {
        let every = Edit { fields: self.config }.folder();
        let seen = |id: &String| Some((id.clone(), self.folder(id)?));
        Some(match self.config.get("question")?.as_str()? {
            "stale" => {
                let screens = every.override_ids();
                let stale = screens.iter().filter_map(seen).filter(|(id, folder)| folder.needs_work(id));
                object(vec![("ids", Value::list(stale.map(|(id, _)| text(&id)).collect()))])
            }
            "follow" => {
                let screens = every.override_ids();
                let outcome =
                    |(id, folder): (String, Folder)| (id.as_str().into(), text(&self.follow(&id, &folder).to_string()));
                let outcomes = Value::Record(Record::from_pairs(screens.iter().filter_map(seen).map(outcome)));
                let due = screens.iter().filter_map(|id| every.record(id)).filter(is_due).map(|record| {
                    let fields = [("id", &record.id), ("request", &record.request), ("reason", &record.reason)];
                    Value::Record(object(fields.map(|(name, field)| (name, text(field))).into()))
                });
                object(vec![("outcomes", outcomes), ("due", Value::list(due.collect()))])
            }
            "pending" => {
                let waiting = every.waiting().into_iter().filter_map(|report| {
                    let id = report.get("id")?.as_str()?.to_owned();
                    Some(Value::Record(beside_base(report, &id, &self.folder(&id)?)))
                });
                object(vec![("changes", Value::list(waiting.collect()))])
            }
            "report" => {
                let Some(base) = self.folder("")?.current_base("") else {
                    return Some(object(vec![("tracked", Value::Bool(false))]));
                };
                let unrecorded = |id: &str| {
                    let reason = text("made before versions were recorded");
                    object(vec![
                        ("id", text(id)),
                        ("state", text("pending")),
                        ("base", text("unknown")),
                        ("reason", reason),
                    ])
                };
                let change = |(id, folder): (String, Folder)| {
                    let report = folder.record(&id).map_or_else(|| unrecorded(&id), |record| record.report());
                    let mut report = beside_base(report, &id, &folder);
                    report.set("shown", Value::Bool(folder.active_override_source(&id).is_some()));
                    Value::Record(report)
                };
                object(vec![
                    ("flavour", text(&base.flavour)),
                    ("build", text(&base.build)),
                    ("loomRevision", Value::Int(base.revision)),
                    ("abi", text(&base.abi)),
                    ("changes", Value::list(every.override_ids().iter().filter_map(seen).map(change).collect())),
                ])
            }
            _ => return None,
        })
    }
}

pub(super) fn answered(config: &[u8], ask: Ask) -> Option<Vec<u8>> {
    let config = json::read(config, 16, 2, true)?;
    let mut answer = String::new();
    json::write_value(&Value::Record(App { config: config.as_record()?, ask }.answer()?), &mut answer);
    Some(answer.into_bytes())
}

/// The answer to one question about all changed screens. The app is asked on the thread of the caller.
pub fn request(config: &[u8], ask: Ask) -> Option<Vec<u8>> {
    on_deep_stack(ask, |ask| answered(config, ask))
}
