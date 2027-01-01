//! `loomc record`: plays a scenario, keeps what each redraw showed, and replays one step.
//!
//! The recording keeps the same things as the Swift `LoomRecordingTrace`: per frame the size, the state, the scroll offset, the
//! inputs since the previous frame and the frame rectangles of the element rows, in a ring of at most 600 frames and 8 MiB.
use crate::runner::elements::Elements;
use super::{
    Arguments, Fields, Query, Record, Row, RowWindow, Scenarios, Screen, Surface, Value, files,
    inspected_rows, located, state, string,
};
use crate::{
    arguments::OPTIONS,
    protocol::{object, printed},
    recording::{EVENT_BYTES, FRAME_BYTES, Frame, Layout, Pending, Ring, Shown, lists, numbers, size},
    runner::Fonts,
};
use loom_compiler::{NodeKind, PropKey};
use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    time::Instant,
};

const SECONDS: f64 = 30.;
const SNAPSHOT_ROWS: usize = 513;
const DETAIL_ROWS: usize = 80;
const DETAIL_TOKENS: usize = 2400;
const SNAPSHOT_TOKENS: usize = 8000;

struct Scroll {
    id: String,
    horizontal: bool,
    offset: f64,
}

struct Page {
    slots: Vec<Value>,
    scroll: Option<Scroll>,
    events: Vec<Value>,
}

impl Shown for Page {
    fn events(&self, _: bool) -> Vec<Value> {
        self.events.clone()
    }
}

struct Inputs(RefCell<Vec<Value>>, Vec<String>);

impl loom_runtime::journal::Trace for Inputs {
    fn delivered(
        &self,
        values: loom_runtime::values::Values<'_>,
        slot: u32,
        value: loom_runtime::model::Value,
    ) {
        let value = super::export(values, value).unwrap_or(Value::Null);
        let name = self.1.get(slot as usize).map_or("", String::as_str);
        let event = object([
            ("kind", Value::string("source")),
            ("name", Value::string(name)),
            ("arguments", Value::list(vec![value])),
        ]);
        let mut pending = self.0.borrow_mut();
        // The mock runner offers the first value of a source twice, under two subscription numbers.
        if pending.last() != Some(&event) {
            pending.push(event)
        }
    }

    fn performed(
        &self,
        values: loom_runtime::values::Values<'_>,
        action: u32,
        element: loom_runtime::model::Value,
        arguments: &[loom_runtime::model::Value],
    ) {
        let convert = |value| super::export(values, value).unwrap_or(Value::Null);
        let id = match convert(element) {
            Value::String(id) => id.to_string(),
            _ => String::new(),
        };
        let mut list = vec![Value::string(&id)];
        list.extend(arguments.iter().map(|v| convert(*v)));
        self.0.borrow_mut().push(object([
            ("kind", Value::string("input")),
            ("name", Value::string(&action.to_string())),
            ("arguments", Value::list(list)),
        ]))
    }
}

struct Trace {
    inputs: Rc<Inputs>,
    origin: Instant,
    ring: Ring<Page>,
    attached: bool,
    settle: bool,
}

/// The bytes the Swift runtime charges for a value that leaves the runtime, or nothing when it does not fit.
fn trace_size(value: &Value, limit: usize) -> Option<usize> {
    fn charge(value: &Value, remaining: &mut i64, depth: i32) -> bool {
        *remaining -= 16;
        if *remaining < 0 || depth < 0 {
            return false;
        }
        match value {
            Value::String(text) => {
                if text.len() > 1 << 20 {
                    return false;
                }
                *remaining -= text.len() as i64
            }
            Value::List(items) => {
                if items.len() > 100_000 {
                    return false;
                }
                for item in items.iter() {
                    if !charge(item, remaining, depth - 1) {
                        return false;
                    }
                }
            }
            Value::Record(fields) => {
                if fields.len() > 100_000 {
                    return false;
                }
                for (key, item) in fields.iter() {
                    if key.len() > 1 << 20 {
                        return false;
                    }
                    *remaining -= key.len() as i64;
                    if !charge(item, remaining, depth - 1) {
                        return false;
                    }
                }
            }
            _ => (),
        }
        *remaining >= 0
    }
    let mut remaining = limit as i64;
    charge(value, &mut remaining, 32).then(|| limit - remaining as usize)
}

/// The rows of one query, the way the Swift inspector marks a list that hit its limit.
fn inspected(screen: &mut Screen<'_>, query: Query<'_>) -> Result<Vec<Row>, String> {
    let limit = query.limit;
    let mut rows = inspected_rows(screen, &query)?;
    if rows.len() == limit && limit > 1 {
        rows.pop();
        if let Some(last) = rows.last_mut() {
            last.cut()
        }
    }
    Ok(rows)
}

fn snapshot(screen: &mut Screen<'_>) -> Result<Vec<Row>, String> {
    inspected(
        screen,
        Query {
            limit: SNAPSHOT_ROWS,
            budget: SNAPSHOT_TOKENS * 3,
            ..Default::default()
        },
    )
}

pub(super) fn snapshot_content(screen: &mut Screen<'_>) -> Result<i64, String> {
    let rows = snapshot(screen)?;
    Ok(layout(&rows).content.map_or(0, |hash| hash as i64))
}

fn layout(rows: &[Row]) -> Layout {
    Layout::of(rows.iter().map(|row| &row.fields))
}

fn scroll_of(screen: &Screen<'_>) -> Option<Scroll> {
    let count = screen.runtime.instances().len();
    (0..count)
        .find(|&i| {
            screen.viewport.scrollable(i)
                && screen.viewport.furthest(i) > 0.
                && screen.viewport.active(i)
                && screen.viewport.bounds(i).1
                && !screen.ancestors(i).any(|n| screen.hidden(n))
        })
        .map(|i| Scroll {
            id: string(screen, i, PropKey::Id),
            horizontal: super::kind_of(screen, i) == Some(NodeKind::Hscroll),
            offset: screen.viewport.position(i),
        })
}

fn restore(screen: &mut Screen<'_>, saved: &Scroll) -> Result<(), String> {
    let target = if saved.id.is_empty() {
        let count = screen.runtime.instances().len();
        (0..count).find(|&i| {
            screen.viewport.scrollable(i)
                && (saved.horizontal || super::kind_of(screen, i) != Some(NodeKind::Hscroll))
                && screen.viewport.furthest(i) > 0.
                && screen.viewport.active(i)
                && screen.viewport.bounds(i).1
                && !screen.ancestors(i).any(|n| screen.hidden(n))
        })
    } else {
        screen.index(&saved.id)
    };
    let Some(target) = target else { return Ok(()) };
    let delta = saved.offset - screen.viewport.position(target);
    if delta.abs() > 0.001 && screen.viewport.scroll(target, delta) {
        screen.layout()?;
        screen.advance(0.)?
    }
    Ok(())
}

impl Trace {
    fn new(inputs: Rc<Inputs>, seconds: i64, live: bool) -> Self {
        Self {
            inputs,
            origin: Instant::now(),
            ring: Ring::new(seconds, live),
            attached: true,
            settle: false,
        }
    }

    fn capture(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        if self.settle {
            screen.viewport.page.build_settled_rows()
        }
        let rows = snapshot(screen)?;
        let slots = state(screen)?;
        let scroll = scroll_of(screen);
        let pending = std::mem::take(&mut *self.inputs.0.borrow_mut());
        if !self.attached {
            return Ok(());
        }
        let time = self.origin.elapsed().as_secs_f64();
        let mut kept = Pending::default();
        for event in pending {
            let bytes = trace_size(&event, EVENT_BYTES);
            if !kept.add(event, bytes) {
                self.ring.dropped += 1
            }
        }
        let key = Value::list(vec![Value::list(slots.clone()), Value::Null]);
        let Some(bytes) = trace_size(&key, FRAME_BYTES) else {
            self.ring.dropped += 1;
            return Ok(());
        };
        let (events, event_bytes) = kept.take();
        let viewport = screen.viewport.size;
        let page = Page {
            slots,
            scroll,
            events,
        };
        self.ring.push(
            time,
            (viewport.width, viewport.height),
            layout(&rows),
            bytes + event_bytes,
            page,
        );
        Ok(())
    }
}

struct Options<'a> {
    width: Option<f64>,
    step: i64,
    element: Option<&'a str>,
    anonymize: bool,
}

fn validate_screen(document: &loom_compiler::Document, seconds: i64) -> Result<(), String> {
    let sensitive = document.meta.get("sensitive").is_some_and(Value::is_truthy);
    let secret = !super::super::profile::secret_slots(document).is_empty();
    if !(1..=60).contains(&seconds) || sensitive || secret {
        return Err(
            "Recording requires a non-sensitive screen and a duration of 1 to 60 seconds".into(),
        );
    }
    Ok(())
}

fn has_live_secret(screen: &Screen<'_>) -> bool {
    (0..screen.runtime.instances().len()).any(|i| {
        screen.flag(i, PropKey::Secure) || !super::string(screen, i, PropKey::SecretField).is_empty()
    })
}

pub(super) struct LiveRecording {
    trace: Trace,
}

impl LiveRecording {
    pub(super) fn start(screen: &mut Screen<'_>, seconds: i64) -> Result<Self, String> {
        validate_screen(screen.doc, seconds)?;
        if has_live_secret(screen) {
            return Err("Cannot record a secure or already recorded view".into());
        }
        let names = screen
            .doc
            .state
            .iter()
            .map(|s| s.name.to_string())
            .collect();
        let inputs = Rc::new(Inputs(RefCell::new(vec![]), names));
        let mut recording = Self {
            trace: Trace::new(inputs, seconds, true),
        };
        recording.trace.capture(screen)?;
        Ok(recording)
    }

    pub(super) fn is_recording(&self) -> bool {
        self.trace.attached
    }

    pub(super) fn inputs(&self) -> Rc<dyn loom_runtime::journal::Trace> {
        self.trace.inputs.clone()
    }

    pub(super) fn capture(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        if !self.trace.attached {
            return Ok(());
        }
        if has_live_secret(screen) {
            self.reset();
            return Ok(());
        }
        self.trace.capture(screen)
    }

    pub(super) fn detach(&mut self) {
        self.trace.attached = false;
        self.trace.inputs.0.borrow_mut().clear();
    }

    fn reset(&mut self) {
        self.detach();
        self.trace.ring.clear();
    }

    pub(super) fn summary(&self) -> Record {
        self.trace.ring.summary(self.trace.attached)
    }

    pub(super) fn export(&self) -> Result<String, String> {
        let folder = std::env::temp_dir().join("loom-recordings");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700));
        }
        let file = folder.join(format!("{}.json", crate::inspector::generate_token()));
        let ring = &self.trace.ring;
        ring.export(&file, ring.frames.iter().map(|frame| frame.page.slots.clone()))?;
        Ok(file.to_string_lossy().into_owned())
    }

    pub(super) fn step(&self, index: Option<i64>, direction: Option<&str>) -> Result<usize, String> {
        self.trace.ring.step(index, direction)
    }

    pub(super) fn replay_on(
        &mut self,
        prepared: &mut super::Prepared<'_>,
        scenario: &crate::scenario::Scenario,
        index: Option<i64>,
        direction: Option<&str>,
        element: Option<&str>,
        anonymize: bool,
    ) -> Result<Record, String> {
        let next = self.step(index, direction)?;
        let options = Options {
            width: None,
            step: next as i64,
            element,
            anonymize,
        };
        let value = replay_page(prepared, scenario, &self.trace, next, &options)?;
        self.trace.ring.cursor = next;
        match value {
            Value::Record(record) => Ok(record),
            _ => Err("Replay did not produce a record".into()),
        }
    }
}

pub(super) fn with_page<T>(
    file: &Path,
    env: &super::Environment,
    run: impl FnOnce(&mut super::Prepared<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let source =
        String::from_utf8(files::bytes(file, 1 << 20, false)?).map_err(|_| "invalid UTF-8")?;
    let (compiled, libraries) = super::compiled(file, &source, env, true)?;
    let mut prepared = located(file, compiled, &libraries, env, None)?;
    run(&mut prepared)
}

fn record(
    file: &Path,
    env: &super::Environment,
    case: &str,
    options: &Options<'_>,
) -> Result<Value, String> {
    if let Some(width) = options.width
        && !(width.is_finite() && (1.0..=4096.).contains(&width))
    {
        return Err("Invalid width".into());
    }
    let scenarios = Scenarios::load(file)?;
    let scenario = scenarios.resolve(case)?.clone();
    let trace = with_page(file, env, |prepared| {
        validate_screen(&prepared.compiled, SECONDS as i64)?;
        let names = prepared
            .compiled
            .state
            .iter()
            .map(|s| s.name.to_string())
            .collect();
        let inputs = Rc::new(Inputs(RefCell::new(vec![]), names));
        let trace = Rc::new(RefCell::new(Trace::new(inputs.clone(), SECONDS as i64, false)));
        let watcher = trace.clone();
        prepared.simulate_mocks = true;
        prepared.observer = Some(Rc::new(move |screen| watcher.borrow_mut().capture(screen)));
        scenario.validate(&prepared.compiled, prepared.registry)?;
        let _watching = loom_runtime::journal::Tracing::start(inputs);
        Screen::run_rows(prepared, &scenario, RowWindow::Nearest, |screen| {
            if has_live_secret(screen) {
                return Err("Cannot record a secure or already recorded view".into());
            }
            if !scenario.actions.is_empty() {
                screen.viewport.page.row_keep = Some(4.)
            }
            for action in &scenario.actions {
                screen.action(action)?;
                if action.contains("set") {
                    screen.updated()?
                }
                screen.updated()?
            }
            if let Some(width) = options.width {
                screen.viewport.size.width = width;
                screen.layout()?;
                screen.advance(0.)?;
                screen.updated()?
            }
            trace.borrow_mut().attached = false;
            Ok(())
        })?;
        drop(_watching);
        Ok(trace)
    })?;
    let trace = trace.borrow();
    replay(file, env, &scenario, &trace, options)
}

fn replay(
    file: &Path,
    env: &super::Environment,
    scenario: &crate::scenario::Scenario,
    trace: &Trace,
    options: &Options<'_>,
) -> Result<Value, String> {
    let next = trace.ring.step(Some(options.step), None)?;
    with_page(file, env, |prepared| {
        replay_page(prepared, scenario, trace, next, options)
    })
}

fn replay_page(
    prepared: &mut super::Prepared<'_>,
    scenario: &crate::scenario::Scenario,
    trace: &Trace,
    next: usize,
    options: &Options<'_>,
) -> Result<Value, String> {
    let frame = &trace.ring.frames[next];
    let names: Vec<String> = prepared
        .compiled
        .state
        .iter()
        .map(|s| s.name.to_string())
        .collect();
    let mut replayed = scenario.clone();
    replayed.actions.clear();
    replayed.width = Some(frame.size.0);
    replayed.height = Some(frame.size.1);
    replayed.state = names
        .iter()
        .cloned()
        .zip(frame.page.slots.iter().cloned())
        .collect();
    let window = if trace.ring.live {
        RowWindow::Standard
    } else {
        RowWindow::Nearest
    };
    let surface = Surface {
        rows: window,
        suspend_sources: true,
        ..Surface::default()
    };
    let (rows, tree) = Screen::run_on(prepared, &replayed, surface, |screen| {
        if let Some(saved) = &frame.page.scroll {
            restore(screen, saved)?
        }
        let rows = snapshot(screen)?;
        let tree = inspected(
            screen,
            Query {
                limit: DETAIL_ROWS,
                budget: DETAIL_TOKENS * 3,
                element: options.element,
                question: None,
                detailed: true,
            },
        )?;
        Ok((rows, tree))
    })?;
    let mask = options.anonymize || trace.ring.live;
    let tree: Vec<Value> = tree
        .into_iter()
        .map(|row| {
            if !mask {
                return row.fields;
            }
            let Value::Record(fields) = &row.fields else {
                return row.fields;
            };
            Value::Record(Record::from_pairs(
                fields
                    .iter()
                    .filter(|(key, _)| matches!(&***key, "kind" | "frame" | "depth"))
                    .map(|(key, value)| (key.clone(), value.clone())),
            ))
        })
        .collect();
    let names = names.iter().map(String::as_str);
    let mut reply = trace.ring.reply(
        next,
        names.zip(frame.page.slots.iter().cloned()),
        &layout(&rows),
        options.anonymize,
        trace.attached,
    );
    reply.set("tree", Value::list(tree));
    Ok(Value::Record(reply))
}

pub fn command(args: &[String], fonts: Fonts) -> Result<String, String> {
    let mut allowed = OPTIONS.to_vec();
    allowed.retain(|name| matches!(*name, "--repo" | "--prelude"));
    if matches!(fonts, Fonts::Host(_)) {
        allowed.push("--profile");
    }
    allowed.extend([
        "--step",
        "--scenario",
        "--width",
        "--element",
        "--anonymize",
    ]);
    let parsed = Arguments::parse("record", args, &allowed, &[])?;
    let mut configured = parsed.runtime_environment()?.measured_with(fonts);
    parsed.require("record", 1..=1)?;
    let value = |name: &str| parsed.values.get(name).copied();
    let anonymize = parsed.anonymize()?;
    let file = files::screen(configured.root.as_deref(), parsed.words[0])
        .ok_or_else(|| format!("screen or path not found: {}", parsed.words[0]))?;
    crate::runner::strings::load_nearby(&file, &mut configured.env)?;
    let width = parsed.number("--width")?;
    let step = parsed.integer("--step")?.unwrap_or(-1);
    let options = Options {
        width,
        step,
        element: value("--element"),
        anonymize,
    };
    let mut report = record(
        &file,
        &configured.env,
        value("--scenario").unwrap_or("default"),
        &options,
    )?;
    if parsed.json
        && let Value::Record(fields) = &mut report
    {
        fields.set("ok", Value::Bool(true))
    }
    Ok(printed(&report))
}

pub(crate) struct SavedRecording {
    recording: LiveRecording,
    scenario: crate::scenario::Scenario,
}

fn map_to_value(map: &std::collections::BTreeMap<String, Value>) -> Value {
    Value::Record(Record::from_pairs(
        map.iter()
            .map(|(k, v)| (std::rc::Rc::from(k.as_str()), v.clone())),
    ))
}

fn value_to_map(value: &Value) -> std::collections::BTreeMap<String, Value> {
    value
        .as_record()
        .map(|record| {
            record
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn encode_scenario(scenario: &crate::scenario::Scenario) -> Value {
    let mut record = Record::empty();
    record.set("libraries", map_to_value(&scenario.libraries));
    record.set("strings", map_to_value(&scenario.strings));
    if let Some(theme) = &scenario.theme {
        record.set("theme", Value::string(theme));
    }
    if let Some(direction) = &scenario.direction {
        record.set("direction", Value::string(direction));
    }
    if let Some(width) = scenario.width {
        record.set("width", Value::Double(width));
    }
    if let Some(height) = scenario.height {
        record.set("height", Value::Double(height));
    }
    Value::Record(record)
}

fn decode_scenario(value: &Value) -> crate::scenario::Scenario {
    crate::scenario::Scenario {
        libraries: value_to_map(value.field("libraries")),
        strings: value_to_map(value.field("strings")),
        theme: value.string("theme").map(str::to_owned),
        direction: value.string("direction").map(str::to_owned),
        width: value.field("width").as_double(),
        height: value.field("height").as_double(),
        ..crate::scenario::Scenario::default()
    }
}

fn encode_frame(frame: &Frame<Page>) -> Value {
    let scroll = match &frame.page.scroll {
        Some(scroll) => object([
            ("id", Value::string(&scroll.id)),
            ("horizontal", Value::Bool(scroll.horizontal)),
            ("offset", Value::Double(scroll.offset)),
        ]),
        None => Value::Null,
    };
    let content = match frame.layout.content {
        Some(hash) => Value::string(&format!("{hash:016x}")),
        None => Value::Null,
    };
    object([
        ("time", Value::Double(frame.time)),
        ("size", size(frame.size)),
        ("slots", Value::list(frame.page.slots.clone())),
        ("scroll", scroll),
        ("events", Value::list(frame.page.events.clone())),
        ("geometry", lists(&frame.layout.geometry)),
        ("content", content),
        ("bytes", Value::Int(frame.bytes as i64)),
    ])
}

fn decode_frame(value: &Value) -> Option<Frame<Page>> {
    let size = value.field("size").as_list()?;
    if size.len() != 2 {
        return None;
    }
    let width = size[0].as_double()?;
    let height = size[1].as_double()?;
    let scroll = value.field("scroll").as_record().and_then(|record| {
        Some(Scroll {
            id: record.get("id")?.as_str()?.to_owned(),
            horizontal: matches!(record.get("horizontal"), Some(Value::Bool(true))),
            offset: record.get("offset")?.as_double()?,
        })
    });
    let content = value
        .string("content")
        .and_then(|hex| u64::from_str_radix(hex, 16).ok());
    Some(Frame {
        time: value.field("time").as_double().unwrap_or(0.),
        size: (width, height),
        layout: Layout {
            geometry: value
                .field("geometry")
                .as_list()?
                .iter()
                .map(numbers)
                .collect::<Option<_>>()?,
            content,
        },
        bytes: value.integer("bytes").unwrap_or(0).max(0) as usize,
        page: Page {
            slots: value.field("slots").as_list()?.to_vec(),
            scroll,
            events: value.field("events").as_list()?.to_vec(),
        },
    })
}

impl SavedRecording {
    pub(crate) fn record_scenario(
        file: &Path,
        scenario_file: Option<&Path>,
        env: &super::Environment,
        case: &str,
        seconds: i64,
    ) -> Result<Self, String> {
        let scenarios = if Scenarios::sidecars(file).next().is_some() {
            Scenarios::load(file)?
        } else if let Some(fallback) = scenario_file {
            Scenarios::load(fallback)?
        } else {
            Scenarios::load(file)?
        };
        let scenario = scenarios.resolve(case)?.clone();
        let trace = with_page(file, env, |prepared| {
            validate_screen(&prepared.compiled, seconds)?;
            let names = prepared
                .compiled
                .state
                .iter()
                .map(|s| s.name.to_string())
                .collect();
            let inputs = Rc::new(Inputs(RefCell::new(vec![]), names));
            let trace = Rc::new(RefCell::new(Trace::new(inputs.clone(), seconds, false)));
            let watcher = trace.clone();
            prepared.simulate_mocks = true;
            prepared.observer = Some(Rc::new(move |screen| watcher.borrow_mut().capture(screen)));
            scenario.validate(&prepared.compiled, prepared.registry)?;
            let _watching = loom_runtime::journal::Tracing::start(inputs);
            Screen::run_rows(prepared, &scenario, RowWindow::Nearest, |screen| {
                if has_live_secret(screen) {
                    return Err("Cannot record a secure or already recorded view".into());
                }
                if !scenario.actions.is_empty() {
                    screen.viewport.page.row_keep = Some(4.)
                }
                for action in &scenario.actions {
                    screen.action(action)?;
                    if action.contains("set") {
                        screen.updated()?
                    }
                    screen.updated()?
                }
                trace.borrow_mut().attached = false;
                Ok(())
            })?;
            drop(_watching);
            prepared.observer = None;
            let trace = Rc::try_unwrap(trace)
                .map_err(|_| "recording trace still referenced".to_owned())?
                .into_inner();
            Ok(trace)
        })?;
        Ok(Self {
            recording: LiveRecording { trace },
            scenario,
        })
    }

    pub(crate) fn summary(&self) -> Record {
        self.recording.summary()
    }

    pub(crate) fn detach(&mut self) {
        self.recording.detach()
    }

    pub(crate) fn export(&self) -> Result<String, String> {
        self.recording.export()
    }

    pub(crate) fn replay(
        &mut self,
        file: &Path,
        env: &super::Environment,
        index: Option<i64>,
        direction: Option<&str>,
        element: Option<&str>,
        anonymize: bool,
    ) -> Result<Record, String> {
        self.recording.step(index, direction)?;
        let scenario = self.scenario.clone();
        with_page(file, env, |prepared| {
            self.recording
                .replay_on(prepared, &scenario, index, direction, element, anonymize)
        })
    }

    pub(crate) fn save(&self, path: &Path) -> Result<(), String> {
        let trace = &self.recording.trace;
        let payload = object([
            ("seconds", Value::Int(trace.ring.seconds)),
            ("live", Value::Bool(trace.ring.live)),
            ("dropped", Value::Int(trace.ring.dropped as i64)),
            ("cursor", Value::Int(trace.ring.cursor as i64)),
            ("attached", Value::Bool(trace.attached)),
            ("scenario", encode_scenario(&self.scenario)),
            (
                "frames",
                Value::list(trace.ring.frames.iter().map(encode_frame).collect()),
            ),
        ]);
        let data = crate::protocol::encode(&payload);
        let folder = path.parent().ok_or("Could not save recording")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(folder)
                .map_err(|_| "Could not save recording".to_owned())?;
            let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
        }
        #[cfg(not(unix))]
        std::fs::create_dir_all(folder).map_err(|_| "Could not save recording".to_owned())?;
        let temp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        options
            .open(&temp)
            .and_then(|mut file| file.write_all(data.as_bytes()))
            .map_err(|_| "Could not save recording".to_owned())?;
        std::fs::rename(&temp, path).map_err(|_| {
            let _ = std::fs::remove_file(&temp);
            "Could not save recording".to_owned()
        })
    }

    pub(crate) fn load(path: &Path) -> Result<Option<Self>, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Could not load recording".into()),
        };
        let parsed = crate::json::read(&bytes, 1_000_000, 64, false)
            .ok_or("Could not load recording")?;
        let frames = parsed
            .field("frames")
            .as_list()
            .and_then(|items| items.iter().map(decode_frame).collect::<Option<Vec<_>>>())
            .ok_or("Could not load recording")?;
        let storage = frames.iter().map(|frame| frame.bytes).sum();
        let trace = Trace {
            inputs: Rc::new(Inputs(RefCell::new(vec![]), vec![])),
            origin: Instant::now(),
            ring: Ring {
                seconds: parsed.integer("seconds").unwrap_or(SECONDS as i64),
                live: matches!(parsed.field("live"), Value::Bool(true)),
                frames,
                storage,
                dropped: parsed.integer("dropped").unwrap_or(0).max(0) as usize,
                cursor: parsed.integer("cursor").unwrap_or(0).max(0) as usize,
            },
            attached: matches!(parsed.field("attached"), Value::Bool(true)),
            settle: false,
        };
        Ok(Some(Self {
            recording: LiveRecording { trace },
            scenario: decode_scenario(parsed.field("scenario")),
        }))
    }
}
