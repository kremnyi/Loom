#![forbid(unsafe_code)]
mod support;

use loom_tools::{
    Value, json,
    protocol::{Fields, encode, object},
    recording::{EVENT_BYTES, Layout, Pending, Ring, Shown},
};
use std::fs;

struct Page(&'static str, i64);

impl Page {
    fn state(&self) -> Vec<Value> {
        vec![Value::Int(self.1), Value::string(self.0)]
    }
}

impl Shown for Page {
    fn events(&self, _: bool) -> Vec<Value> {
        let event = r#"{"kind":"action","name":"rename","arguments":["Ann",{"id":"ab"},3]}"#;
        vec![json::parse(event).unwrap(), Value::Null]
    }
}

fn rows(text: &str, x: i64) -> Layout {
    let row = format!(
        r#"{{"kind":"text","id":"name","text":"{text}","depth":0,"frame":[{x},0,120,20]}}"#
    );
    Layout::of([json::parse(&row).unwrap()].iter())
}

fn ring(seconds: i64, live: bool, times: &[f64]) -> Ring<Page> {
    let mut ring = Ring::new(seconds, live);
    for (step, time) in times.iter().enumerate() {
        ring.push(
            *time,
            (320., 240.),
            rows("Bob", 0),
            40,
            Page("Bob", step as i64 + 2),
        );
    }
    ring
}

#[test]
fn old_frames_leave_when_time_count_or_storage_runs_out() {
    let mut recent = ring(1, false, &[1., 2., 3.]);
    assert_eq!(
        recent.frames.iter().map(|f| f.page.1).collect::<Vec<_>>(),
        [3, 4]
    );
    assert_eq!(recent.storage, 2 * (40 + 256 + 80));
    recent.cursor = 1;
    assert_eq!(
        recent.push(4., (1., 1.), rows("Bob", 0), 0, Page("Bob", 5)),
        1
    );
    assert_eq!(recent.cursor, 0);
    assert_eq!(
        recent.push(9., (1., 1.), rows("Bob", 0), 0, Page("Bob", 6)),
        2
    );
    assert_eq!(
        (recent.cursor, recent.frames.len(), recent.storage),
        (0, 1, 336)
    );

    let many = ring(60, false, &[0.; 601]);
    assert_eq!((many.frames.len(), many.frames[0].page.1), (600, 3));

    let mut large = ring(60, false, &[]);
    let part = (2 << 20) - 336;
    let gone =
        [0, 1, 2, 3, 4].map(|n| large.push(0., (1., 1.), rows("Bob", 0), part, Page("Bob", n)));
    assert_eq!(gone, [0, 0, 0, 0, 1]);
    assert_eq!(large.storage, 8 << 20);
    large.dropped = 2;
    large.clear();
    assert_eq!(
        (
            large.frames.len(),
            large.storage,
            large.cursor,
            large.dropped
        ),
        (0, 0, 0, 2)
    );
}

#[test]
fn a_step_is_an_index_or_a_direction() {
    let mut ring = ring(30, false, &[0., 1.]);
    assert_eq!(ring.step(None, None), Ok(0));
    assert_eq!(ring.step(Some(-1), None), Ok(1));
    assert_eq!(ring.step(Some(5), Some("forward")), Ok(1));
    let missing = |step| Err(format!("No frame at step {step}, retained 2"));
    assert_eq!(ring.step(None, Some("back")), missing(-1));
    assert_eq!(ring.step(Some(-2), None), missing(-2));
    ring.cursor = 1;
    assert_eq!(ring.step(None, Some("back")), Ok(0));
    assert_eq!(ring.step(None, Some("forward")), missing(2));
    assert_eq!(
        ring.step(None, Some("up")),
        Err("Expected back or forward".into())
    );
}

#[test]
fn a_reply_compares_the_layout_and_masks_private_text() {
    let names = ["n", "label"];
    let ask = |ring: &Ring<Page>, step, layout: Layout, anonymize| {
        encode(&Value::Record(ring.reply(
            step,
            names.into_iter().zip(ring.frames[step].page.state()),
            &layout,
            anonymize,
            false,
        )))
    };
    let mock = ring(1, false, &[1., 2., 3.]);
    let reply = json::parse(&ask(&mock, 1, rows("Bob", 0), false)).unwrap();
    for (key, expected) in [
        ("frames", "2"),
        ("recording", "false"),
        ("seconds", "1"),
        ("mode", r#""mock""#),
        ("dropped", "0"),
        ("step", "1"),
        ("ms", "1000"),
        ("complete", "true"),
        ("geometryMatched", "true"),
        ("matched", "true"),
        ("anonymized", "false"),
    ] {
        assert_eq!(encode(reply.field(key)), expected, "{key}");
    }
    let state = reply.field("state");
    assert_eq!(
        (state.integer("n"), state.string("label")),
        (Some(4), Some("Bob"))
    );

    let other = json::parse(&ask(&mock, 1, rows("Ann", 0), false)).unwrap();
    assert_eq!(other.field("geometryMatched"), &Value::Bool(true));
    assert_eq!(other.field("matched"), &Value::Bool(false));
    let moved = json::parse(&ask(&mock, 1, rows("Bob", 1), false)).unwrap();
    assert_eq!(moved.field("geometryMatched"), &Value::Bool(false));
    assert_eq!(moved.field("matched"), &Value::Bool(false));

    let live = ring(1, true, &[1.]);
    for reply in [
        ask(&mock, 0, rows("Bob", 0), true),
        ask(&live, 0, rows("Bob", 0), false),
    ] {
        let reply = json::parse(&reply).unwrap();
        assert_eq!(reply.field("anonymized"), &Value::Bool(true));
        assert_eq!(reply.field("state").string("label"), Some("xxx"));
        let events = encode(reply.field("events"));
        assert!(
            !events.contains("rename") && !events.contains("Ann"),
            "{events}"
        );
        assert!(events.contains(r#"["xxx",[["xx","xx"]],3]"#), "{events}");
    }
}

#[test]
fn a_long_list_of_rows_is_not_complete() {
    let row = object([("frame", Value::list(vec![Value::Int(1)]))]);
    let of = |count| Layout::of(vec![row.clone(); count].iter());
    assert!(of(512).content.is_some());
    assert_eq!((of(513).content, of(513).geometry.len()), (None, 512));
}

#[test]
fn pending_events_stop_at_their_count_and_size() {
    let mut events = Pending::default();
    assert!((0..256).all(|n| events.add(n, Some(1))));
    assert!(!events.add(256, Some(1)));
    assert_eq!(events.take().1, 256);
    assert!(events.add(0, Some(EVENT_BYTES - 1)));
    assert!(!events.add(1, Some(2)) && !events.add(1, None));
    assert!(events.add(1, Some(1)));
    assert_eq!(events.take(), (vec![0, 1], EVENT_BYTES));
    assert_eq!(events.take(), (vec![], 0));
}

#[test]
fn an_export_is_private_and_masked() {
    let folder = support::Folder::new();
    let file = folder.join("Loom/Recordings/one.json");
    let empty = ring(1, false, &[]);
    assert_eq!(
        empty.export(&file, std::iter::empty()),
        Err("No recorded frames".into())
    );
    assert!(!folder.join("Loom").exists());
    let ring = ring(1, false, &[1., 2., 3.]);
    let states = || ring.frames.iter().map(|frame| frame.page.state());
    ring.export(&file, states()).unwrap();
    let step = |ms, n| {
        format!(
            r#"{{"events":[{{"arguments":["xxx",[["xx","xx"]],3],"kind":"action"}}],"frames":[[0,0,120,20]],"ms":{ms},"size":[320,240],"state":[{n},"xxx"]}}"#
        )
    };
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!(
            r#"{{"anonymized":true,"steps":[{},{}]}}"#,
            step(0, 3),
            step(1000, 4)
        )
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode =
            |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&file), mode(file.parent().unwrap())), (0o600, 0o700));
    }
    assert_eq!(
        ring.export(&file, states()),
        Err("Could not save recording".into())
    );
}
