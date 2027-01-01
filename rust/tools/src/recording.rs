use crate::{
    Record, Value,
    inspector::protocol::sorted_json,
    protocol::{Fields, object},
};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    io::Write,
    path::Path,
};

pub const EVENT_BYTES: usize = 524288;
pub const FRAME_BYTES: usize = 2 << 20;
const STORAGE: usize = 8 << 20;
const FRAMES: usize = 600;
const EVENTS: usize = 256;
const ROWS: usize = 512;

pub trait Shown {
    fn events(&self, masked: bool) -> Vec<Value>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub geometry: Vec<Vec<i64>>,
    pub content: Option<u64>,
}

impl Layout {
    pub fn of<'a>(rows: impl ExactSizeIterator<Item = &'a Value>) -> Self {
        let whole = rows.len() <= ROWS;
        let mut hash = DefaultHasher::new();
        let mut geometry = vec![];
        for row in rows.take(ROWS) {
            for key in ["kind", "id", "text"] {
                row.string(key).hash(&mut hash)
            }
            row.integer("depth").hash(&mut hash);
            match row.field("value") {
                Value::Double(n) => Some(n.to_bits()),
                _ => row.string("bits").and_then(|bits| bits.parse::<u64>().ok()),
            }
            .hash(&mut hash);
            match row.field("tappable") {
                Value::Bool(v) => Some(*v),
                _ => None,
            }
            .hash(&mut hash);
            geometry.extend(numbers(row.field("frame")));
        }
        Self {
            geometry,
            content: whole.then(|| hash.finish()),
        }
    }
}

pub fn numbers(list: &Value) -> Option<Vec<i64>> {
    list.as_list()?.iter().map(Value::as_int).collect()
}

pub fn lists(geometry: &[Vec<i64>]) -> Value {
    let list = |row: &Vec<i64>| Value::list(row.iter().copied().map(Value::Int).collect());
    Value::list(geometry.iter().map(list).collect())
}

pub struct Pending<T> {
    items: Vec<T>,
    bytes: usize,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self {
            items: vec![],
            bytes: 0,
        }
    }
}

impl<T> Pending<T> {
    pub fn remaining(&self) -> usize {
        if self.items.len() < EVENTS {
            EVENT_BYTES - self.bytes
        } else {
            0
        }
    }

    pub fn add(&mut self, event: T, bytes: Option<usize>) -> bool {
        let Some(bytes) =
            bytes.filter(|bytes| self.items.len() < EVENTS && *bytes <= self.remaining())
        else {
            return false;
        };
        self.bytes += bytes;
        self.items.push(event);
        true
    }

    pub fn take(&mut self) -> (Vec<T>, usize) {
        let taken = std::mem::take(self);
        (taken.items, taken.bytes)
    }
}

pub struct Frame<P> {
    pub time: f64,
    pub size: (f64, f64),
    pub layout: Layout,
    pub bytes: usize,
    pub page: P,
}

pub struct Ring<P> {
    pub seconds: i64,
    pub live: bool,
    pub frames: Vec<Frame<P>>,
    pub storage: usize,
    pub dropped: usize,
    pub cursor: usize,
}

impl<P: Shown> Ring<P> {
    pub fn new(seconds: i64, live: bool) -> Self {
        Self {
            seconds,
            live,
            frames: vec![],
            storage: 0,
            dropped: 0,
            cursor: 0,
        }
    }

    pub fn push(
        &mut self,
        time: f64,
        size: (f64, f64),
        layout: Layout,
        bytes: usize,
        page: P,
    ) -> usize {
        let bytes = bytes + 256 + layout.geometry.len() * 80;
        let mut kept = self.frames.len();
        let gone = self
            .frames
            .iter()
            .take_while(|first| {
                let full = time - first.time > self.seconds as f64
                    || kept >= FRAMES
                    || self.storage + bytes > STORAGE;
                if full {
                    kept -= 1;
                    self.storage -= first.bytes;
                }
                full
            })
            .count();
        self.frames.drain(..gone);
        self.cursor = self.cursor.saturating_sub(gone);
        self.frames.push(Frame {
            time,
            size,
            layout,
            bytes,
            page,
        });
        self.storage += bytes;
        gone
    }

    pub fn clear(&mut self) {
        self.frames.clear();
        self.storage = 0;
        self.cursor = 0;
    }

    pub fn summary(&self, recording: bool) -> Record {
        let mut record = Record::empty();
        record.set("frames", Value::Int(self.frames.len() as i64));
        record.set("recording", Value::Bool(recording));
        record.set("seconds", Value::Int(self.seconds));
        record.set(
            "mode",
            Value::string(if self.live { "local" } else { "mock" }),
        );
        record.set("dropped", Value::Int(self.dropped as i64));
        record
    }

    pub fn step(&self, index: Option<i64>, direction: Option<&str>) -> Result<usize, String> {
        let count = self.frames.len() as i64;
        let next = match direction {
            Some("back") => self.cursor as i64 - 1,
            Some("forward") => self.cursor as i64 + 1,
            Some(_) => return Err("Expected back or forward".into()),
            None if index == Some(-1) => count - 1,
            None => index.unwrap_or(0),
        };
        if !(0..count).contains(&next) {
            return Err(format!("No frame at step {next}, retained {count}"));
        }
        Ok(next as usize)
    }

    fn age(&self, frame: &Frame<P>) -> Value {
        Value::Int(((frame.time - self.frames[0].time) * 1000.) as i64)
    }

    pub fn reply<'a>(
        &self,
        step: usize,
        state: impl Iterator<Item = (&'a str, Value)>,
        layout: &Layout,
        anonymize: bool,
        recording: bool,
    ) -> Record {
        let frame = &self.frames[step];
        let mask = anonymize || self.live;
        let same = frame.layout.geometry == layout.geometry;
        let complete = frame.layout.content.is_some() && layout.content.is_some();
        let state =
            state.map(|(name, value)| (name.into(), if mask { masked(&value) } else { value }));
        let events = frame.page.events(mask);
        let mut reply = self.summary(recording);
        reply.set("step", Value::Int(step as i64));
        reply.set("ms", self.age(frame));
        reply.set("size", size(frame.size));
        reply.set("complete", Value::Bool(complete));
        reply.set("geometryMatched", Value::Bool(same));
        reply.set("matched", Value::Bool(complete && frame.layout == *layout));
        reply.set("anonymized", Value::Bool(mask));
        reply.set("state", Value::Record(Record::from_pairs(state)));
        reply.set(
            "events",
            if mask {
                masked_events(&events)
            } else {
                Value::list(events)
            },
        );
        reply
    }

    pub fn export(
        &self,
        file: &Path,
        slots: impl ExactSizeIterator<Item = Vec<Value>>,
    ) -> Result<(), String> {
        if self.frames.is_empty() {
            return Err("No recorded frames".into());
        }
        if slots.len() != self.frames.len() {
            return Err("Missing recorded state".into());
        }
        let steps = self.frames.iter().zip(slots).map(|(frame, state)| {
            object([
                ("ms", self.age(frame)),
                ("size", size(frame.size)),
                ("state", Value::list(state.iter().map(masked).collect())),
                ("events", masked_events(&frame.page.events(true))),
                ("frames", lists(&frame.layout.geometry)),
            ])
        });
        let data = sorted_json(&object([
            ("anonymized", Value::Bool(true)),
            ("steps", Value::list(steps.collect())),
        ]));
        private_file(file, &data).map_err(|_| "Could not save recording".into())
    }
}

fn private_file(file: &Path, data: &str) -> std::io::Result<()> {
    let mut folder = std::fs::DirBuilder::new();
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        folder.mode(0o700);
        options.mode(0o600);
    }
    if let Some(parent) = file.parent() {
        folder.recursive(true).create(parent)?
    }
    options.write(true).create_new(true);
    #[cfg(not(windows))]
    {
        options.open(file)?.write_all(data.as_bytes())
    }
    #[cfg(windows)]
    {
        let temporary = file.with_extension("json.partial");
        let mut out = options.open(&temporary)?;
        let written = out.write_all(data.as_bytes());
        drop(out);
        let saved = written.and_then(|()| std::fs::hard_link(&temporary, file));
        let _ = std::fs::remove_file(temporary);
        saved
    }
}

pub fn size((width, height): (f64, f64)) -> Value {
    Value::list(vec![Value::Double(width), Value::Double(height)])
}

fn mask(text: &str) -> Value {
    Value::string(&"x".repeat(loom_strings::characters(text).count()))
}

pub fn masked(value: &Value) -> Value {
    match value {
        Value::String(text) => mask(text),
        Value::List(items) => Value::list(items.iter().map(masked).collect()),
        Value::Record(fields) => {
            let mut pairs: Vec<_> = fields.iter().collect();
            pairs.sort_by(|a, b| a.0.cmp(b.0));
            let pair = |(key, item): (&std::rc::Rc<str>, &Value)| {
                Value::list(vec![mask(key), masked(item)])
            };
            Value::list(pairs.into_iter().map(pair).collect())
        }
        other => other.clone(),
    }
}

pub fn masked_events(events: &[Value]) -> Value {
    Value::list(
        events
            .iter()
            .filter(|event| event.as_record().is_some())
            .map(|event| {
                object([
                    ("kind", Value::string(event.string("kind").unwrap_or(""))),
                    ("arguments", masked(event.field("arguments"))),
                ])
            })
            .collect(),
    )
}
