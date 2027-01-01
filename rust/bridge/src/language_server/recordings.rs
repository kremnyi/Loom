use loom_compiler::{Value, json, language::Fields};
use loom_tools::{
    protocol::encode,
    recording::{FRAME_BYTES, Layout, Pending, Ring, Shown},
};
use std::{
    path::Path,
    sync::{Mutex, PoisonError},
    time::Instant,
};

const SPANS: &str = "\0";

struct Page {
    events: Vec<String>,
}

impl Shown for Page {
    fn events(&self, masked: bool) -> Vec<Value> {
        self.events
            .iter()
            .map(|event| value(event, masked))
            .collect()
    }
}

fn value(text: &str, masked: bool) -> Value {
    json::read(text.as_bytes(), 2_000_032, 52, true)
        .map_or(Value::Null, |kept| shown(&kept, masked))
}

fn shown(kept: &Value, masked: bool) -> Value {
    match kept {
        Value::List(items) => Value::list(items.iter().map(|item| shown(item, masked)).collect()),
        Value::Record(fields) => match fields.get(SPANS) {
            Some(text) if masked => text.clone(),
            Some(_) => kept.field("runs").clone(),
            None => Value::Record(loom_compiler::Record::from_pairs(
                fields
                    .iter()
                    .map(|(key, item)| (key.clone(), shown(item, masked))),
            )),
        },
        other => other.clone(),
    }
}

struct Recording {
    ring: Ring<Page>,
    pending: Pending<String>,
    origin: Instant,
}

pub(super) fn open(request: &Value) -> crate::LoomBridgeAnswer {
    crate::keep(
        |_| 0,
        || {
            Some(Mutex::new(Recording {
                ring: Ring::new(
                    request.integer("seconds")?,
                    request.field("live").is_truthy(),
                ),
                pending: Pending::default(),
                origin: Instant::now(),
            }))
        },
    )
}

fn layout(request: &Value) -> Option<Layout> {
    Some(Layout::of(request.field("rows").as_list()?.iter()))
}

impl Recording {
    fn capture(&mut self, request: &Value, time: f64) -> Option<i64> {
        let (events, pending) = self.pending.take();
        let bytes = request.integer("bytes")?;
        let Some(bytes) = usize::try_from(bytes)
            .ok()
            .filter(|bytes| *bytes <= FRAME_BYTES)
        else {
            self.ring.dropped += 1;
            return Some(-1);
        };
        let [width, height] = request.field("size").as_list()? else {
            return None;
        };
        let size = (width.as_finite_double()?, height.as_finite_double()?);
        let page = Page { events };
        let gone = self
            .ring
            .push(time, size, layout(request)?, bytes + pending, page);
        Some(gone as i64)
    }

    fn answer(&mut self, request: &Value) -> Option<Result<Value, String>> {
        let recording = request.field("attached").is_truthy();
        let value = match request.string("action")? {
            "input" => {
                let bytes = usize::try_from(request.integer("bytes")?).ok();
                if !bytes.is_some_and(|size| {
                    size <= self.pending.remaining()
                        && self.pending.add(encode(request.field("event")), Some(size))
                }) {
                    self.ring.dropped += 1
                }
                Value::Int(self.pending.remaining() as i64)
            }
            "detach" => {
                self.pending.take();
                Value::Null
            }
            "reset" => {
                self.pending.take();
                self.ring.clear();
                Value::Null
            }
            "capture" => {
                let time = request
                    .field("time")
                    .as_finite_double()
                    .unwrap_or_else(|| self.origin.elapsed().as_secs_f64());
                Value::Int(self.capture(request, time)?)
            }
            "summary" => Value::Record(self.ring.summary(recording)),
            "step" => {
                let step = self
                    .ring
                    .step(request.integer("index"), request.string("direction"));
                return Some(step.map(|step| Value::Int(step as i64)));
            }
            "replay" => {
                let step = usize::try_from(request.integer("step")?).ok()?;
                self.ring.frames.get(step)?;
                self.ring.cursor = step;
                let names = request
                    .field("names")
                    .as_list()?
                    .iter()
                    .filter_map(Value::as_str);
                let anonymize = request.field("anonymize").is_truthy();
                let slots = request
                    .field("slots")
                    .as_list()?
                    .iter()
                    .map(|slot| shown(slot, anonymize || self.ring.live));
                Value::Record(self.ring.reply(
                    step,
                    names.zip(slots),
                    &layout(request)?,
                    anonymize,
                    recording,
                ))
            }
            "export" => {
                let slots = request.field("slots").as_list()?.iter().map(|state| {
                    state
                        .as_list()
                        .unwrap_or_default()
                        .iter()
                        .map(|slot| shown(slot, true))
                        .collect()
                });
                let saved = self.ring.export(Path::new(request.string("path")?), slots);
                return Some(saved.map(|()| Value::Null));
            }
            _ => return None,
        };
        Some(Ok(value))
    }
}

pub(super) fn call(request: &Value) -> Option<Result<String, String>> {
    let id = request.integer("recording")?.try_into().ok()?;
    let recording = crate::find::<Mutex<Recording>>(id)?;
    let mut recording = recording.lock().unwrap_or_else(PoisonError::into_inner);
    let answer = recording.answer(request)?;
    Some(answer.map(|value| encode(&value)))
}

#[cfg(test)]
mod tests {
    use loom_compiler::{Value, json, language::Fields};

    fn open() -> u64 {
        let input = br#"{"action":"record","seconds":30,"live":false}"#;
        super::super::request(5, input).id
    }

    fn ask(id: u64, action: &str, fields: &str) -> Option<Result<Value, String>> {
        let text =
            format!(r#"{{"operation":"record","recording":{id},"action":"{action}"{fields}}}"#);
        let answer = super::call(&json::parse(&text).unwrap())?;
        Some(answer.map(|text| json::parse(&text).unwrap()))
    }

    const ROWS: &str =
        r#","rows":[{"kind":"text","id":"a","text":"Ann","depth":0,"bits":"7","frame":[0,0,9,9]}]"#;

    fn capture(id: u64, bytes: i64) -> Option<Result<Value, String>> {
        let page = r#","size":[320,240.5]"#;
        ask(id, "capture", &format!("{page}{ROWS},\"bytes\":{bytes}"))
    }

    #[test]
    fn a_recording_keeps_events_masks_rich_text_and_steps_between_frames() {
        let id = open();
        let event = r#","event":{"kind":"action","name":"go","arguments":["Ann"]}"#;
        assert_eq!(
            ask(id, "input", &format!("{event},\"bytes\":60")),
            Some(Ok(Value::Int(524288 - 60)))
        );
        ask(id, "input", &format!("{event},\"bytes\":-1"));
        assert_eq!(capture(id, 90), Some(Ok(Value::Int(0))));
        ask(id, "input", &format!("{event},\"bytes\":60"));
        assert_eq!(capture(id, -1), Some(Ok(Value::Int(-1))));
        assert_eq!(capture(id, 90), Some(Ok(Value::Int(0))));
        let summary = ask(id, "summary", r#","attached":true"#).unwrap().unwrap();
        assert_eq!(
            (summary.integer("frames"), summary.integer("dropped")),
            (Some(2), Some(2))
        );
        assert_eq!(summary.field("recording"), &Value::Bool(true));

        let replay = |step, mask| {
            let slots =
                r#","slots":["Ann",{"\u0000":"rich","runs":[{"text":"rich","bold":true}]},2]"#;
            let more = format!(
                r#","step":{step},"names":["name","rich","n"],"anonymize":{mask}{slots}{ROWS}"#
            );
            ask(id, "replay", &more).unwrap().unwrap()
        };
        let plain = replay(0, false);
        assert_eq!(plain.field("matched"), &Value::Bool(true));
        assert_eq!(plain.field("events").as_list().unwrap().len(), 1);
        let rich = plain.field("state").field("rich").as_list().unwrap();
        assert_eq!(rich[0].string("text"), Some("rich"));
        assert_eq!(
            ask(id, "step", r#","direction":"forward""#),
            Some(Ok(Value::Int(1)))
        );
        let masked = replay(1, true);
        assert_eq!(masked.field("state").string("rich"), Some("xxxx"));
        assert_eq!(masked.field("state").integer("n"), Some(2));
        assert!(masked.field("events").as_list().unwrap().is_empty());
        assert_eq!(ask(id, "step", r#","index":-1"#), Some(Ok(Value::Int(1))));
        assert_eq!(
            ask(id, "step", r#","index":7"#),
            Some(Err("No frame at step 7, retained 2".into()))
        );

        ask(id, "reset", "");
        assert_eq!(
            ask(id, "export", r#","path":"/unused/one.json","slots":[]"#),
            Some(Err("No recorded frames".into()))
        );
        let summary = ask(id, "summary", "").unwrap().unwrap();
        assert_eq!(
            (summary.integer("frames"), summary.integer("dropped")),
            (Some(0), Some(2))
        );
        assert_eq!(ask(id, "unknown", ""), None);
    }

    #[test]
    fn leaving_a_view_drops_the_events_that_wait_for_a_frame() {
        let id = open();
        ask(
            id,
            "input",
            r#","event":{"kind":"action","name":"go","arguments":[]},"bytes":60"#,
        );
        ask(id, "detach", "");
        capture(id, 90);
        let more = format!(r#","step":0,"names":["name"],"slots":[]{ROWS}"#);
        let reply = ask(id, "replay", &more).unwrap().unwrap();
        assert!(reply.field("events").as_list().unwrap().is_empty());
    }
}
