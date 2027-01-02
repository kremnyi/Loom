//! The requests about changed screens: what they write, what they refuse, and what an interrupted request leaves.

use loom_compiler::{
    Record, Value,
    changes::{
        self, OverrideRecord,
        edit::change,
        reconcile,
        record::{base64, object, sha256_text},
        signing::{Signer, encode, mac},
    },
    json,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const KEY: [u8; 32] = [7; 32];
const BASE: &str = "Text(\"one\")\nText(\"two\")\nText(\"three\")\nText(\"four\")\nText(\"five\")\n";
/// The order in which a request writes its files.
const ORDER: [&str; 6] =
    ["home.loom", "home.loom.sig", "home.loom.record", "home.loom.record.sig", "home.loom.history", "home.loom.history.sig"];

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let name = format!("screen-edits-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let entries = fs::read_dir(&self.0).unwrap().flatten();
        entries.map(|e| (e.file_name().into_string().unwrap(), fs::read(e.path()).unwrap())).collect()
    }

    fn restore(&self, files: &BTreeMap<String, Vec<u8>>) {
        for name in self.files().keys() {
            fs::remove_file(self.0.join(name)).unwrap();
        }
        for (name, data) in files {
            fs::write(self.0.join(name), data).unwrap();
        }
    }

    /// A request as the app sends it; `more` replaces the usual fields.
    fn run(&self, op: &str, more: &[(&str, Value)]) -> Result<Record, String> {
        let mut fields = vec![
            ("folder", text(self.0.to_str().unwrap())),
            ("signed", Value::Bool(true)),
            ("key", text(&base64(&KEY))),
            ("now", Value::Double(1_700_000_000.25)),
            ("id", text("home")),
            ("noted", Value::Bool(true)),
            ("base", base("100")),
            ("base source", text(BASE)),
            ("exists", Value::Bool(true)),
            ("op", text(op)),
        ];
        fields.retain(|(name, _)| more.iter().all(|(other, _)| other != name));
        fields.extend(more.iter().cloned());
        change(&Record::from_pairs(fields.into_iter().map(|(name, value)| (name.into(), value))))
    }

    fn write(&self, source: &str) -> Record {
        self.run("write", &[("source", text(source))]).unwrap()
    }

    /// The first request of a step, then the one that finishes it.
    fn step(&self, op: &str, more: &[(&str, Value)]) -> Result<Record, String> {
        let first = self.run(op, more)?;
        let Some(checked) = first.get("checked") else { return Ok(first) };
        let finish = [("checked", checked.clone()), ("from", first.get("from").unwrap().clone())];
        self.run(op, &[more, &finish].concat())
    }

    /// The record of a change, when it may be trusted.
    fn record(&self, id: &str) -> Option<OverrideRecord> {
        changes::Folder::new(&self.0, Some(Rc::new(Signer::new(|| Some(KEY.to_vec())))), true).record(id)
    }

    /// A question about all changes; `app` answers as the app does.
    fn ask(&self, question: &str, app: &dyn Fn(u32, &str) -> Option<Vec<u8>>) -> Record {
        let config = Value::Record(object(vec![
            ("operation", text("changes")),
            ("question", text(question)),
            ("folder", text(self.0.to_str().unwrap())),
            ("signed", Value::Bool(true)),
            ("key", text(&base64(&KEY))),
            ("now", Value::Double(1_700_000_000.25)),
        ]));
        let app = |kind, asked: Vec<u8>| app(kind, str::from_utf8(&asked).unwrap());
        let answer = reconcile::request(json::encode(&config).unwrap().as_bytes(), &app).unwrap();
        json::read(&answer, 1 << 10, 5, true).unwrap().as_record().unwrap().clone()
    }

    /// What became of each change after an update to another base and source.
    fn follow(&self, base: &Value, source: &str) -> BTreeMap<String, String> {
        outcomes(&self.ask("follow", &|kind, _| says(kind, base, source)))
    }
}

/// The app that has every screen, shows `base`, and finds nothing wrong with a merged text.
fn says(kind: u32, base: &Value, source: &str) -> Option<Vec<u8>> {
    match kind {
        1 => Some(state(false, base)),
        2 => Some([source.as_bytes(), &[1]].concat()),
        _ => Some(vec![1]),
    }
}

fn state(locked: bool, base: &Value) -> Vec<u8> {
    let state = object(vec![("locked", Value::Bool(locked)), ("base", base.clone())]);
    json::encode(&Value::Record(state)).unwrap().into_bytes()
}

fn outcomes(answer: &Record) -> BTreeMap<String, String> {
    let outcomes = answer.get("outcomes").and_then(Value::as_record).unwrap();
    outcomes.iter().map(|(id, outcome)| (id.to_string(), outcome.as_str().unwrap().to_owned())).collect()
}

/// The outcome of the change of `home`, which is the only one.
fn home(outcome: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("home".to_owned(), outcome.to_owned())])
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(value: &str) -> Value {
    Value::string(value)
}

fn base(build: &str) -> Value {
    let fields = [("flavour", "app"), ("build", build), ("abi", "a"), ("screen", "")];
    let mut record = Record::from_pairs(fields.map(|(name, value)| (name.into(), text(value))));
    record.set("revision", Value::Int(3));
    Value::Record(record)
}

fn version(answer: &Record) -> i64 {
    match answer.get("cursor").and_then(Value::as_record).and_then(|cursor| cursor.get("version")) {
        Some(Value::Int(version)) => *version,
        other => panic!("no version: {other:?}"),
    }
}

#[test]
fn a_step_hands_the_text_back_and_writes_only_what_was_checked() {
    let folder = Folder::new();
    let (one, two) = (BASE.replace("one", "1"), BASE.replace("one", "2"));
    folder.write(&one);
    assert_eq!(version(&folder.write(&two)), 2);
    let before = folder.files();
    let first = folder.run("undo", &[]).unwrap();
    assert_eq!(first.get("candidate"), Some(&text(&one)));
    assert_eq!(folder.files(), before, "the first request writes nothing");
    let (checked, from) = (first.get("checked").unwrap().clone(), first.get("from").unwrap().clone());

    folder.write(&BASE.replace("one", "3"));
    let edited = folder.files();
    let finish = [("checked", checked), ("from", from)];
    let refused = folder.run("undo", &finish).unwrap_err();
    assert!(refused.contains("nothing was written"), "{refused}");
    assert_eq!(folder.files(), edited);

    folder.restore(&before);
    assert_eq!(version(&folder.run("undo", &finish).unwrap()), 1);
    assert_eq!(fs::read_to_string(folder.0.join("home.loom")).unwrap(), one);
    assert_eq!(version(&folder.step("goto", &[("count", Value::Int(0))]).unwrap()), 0);
    assert!(!folder.0.join("home.loom").exists());
    assert_eq!(version(&folder.step("redo", &[("count", Value::Int(2))]).unwrap()), 2);
}

#[test]
fn a_write_is_refused_when_the_screen_is_not_the_one_that_was_checked() {
    let folder = Folder::new();
    folder.write(&BASE.replace("one", "1"));
    let before = folder.files();
    let source = ("source", text("Text(1)"));
    let stale = [source.clone(), ("from", text("0"))];
    assert!(folder.run("write", &stale).unwrap_err().contains("nothing was written"));
    assert!(folder.run("write", &[source, ("checked", text("0"))]).is_err());
    assert_eq!(folder.files(), before);
}

/// Every state between two files of a write: the next request reads it and finishes its own work.
#[test]
fn an_interrupted_write_leaves_a_folder_that_still_works() {
    let folder = Folder::new();
    folder.write(&BASE.replace("one", "0"));
    folder.write(&BASE.replace("one", "1"));
    let old = folder.files();
    folder.write(&BASE.replace("one", "2"));
    let new = folder.files();
    for done in 0..=ORDER.len() {
        let mut state = old.clone();
        for name in &ORDER[..done] {
            state.insert((*name).into(), new[*name].clone());
        }
        folder.restore(&state);
        let report = folder.run("undo", &[]);
        match done {
            // Only one half of the history is new: its signature refuses it, as it does today.
            5 => assert!(report.unwrap_err().contains("signature check"), "{done}"),
            _ => assert!(report.is_ok(), "{done}: {report:?}"),
        }
        assert_eq!(folder.files(), state, "{done}: reading changes nothing");
        let written = folder.write(&BASE.replace("one", "again"));
        assert!(written.get("diff").is_some(), "{done}");
        assert_eq!(fs::read_to_string(folder.0.join("home.loom")).unwrap(), BASE.replace("one", "again"));
        assert!(folder.run("goto", &[("count", Value::Int(0))]).is_ok(), "{done}");
    }
}

#[test]
fn a_change_follows_an_update_in_one_request() {
    let folder = Folder::new();
    let caller = std::thread::current().id();
    folder.write(&BASE.replace("one", "uno"));
    let (next, new) = (base("101"), BASE.replace("five", "cinque"));
    let asked = RefCell::new(vec![]);
    let update = |problem: &str| {
        folder.ask("follow", &|kind, about| {
            assert_eq!(std::thread::current().id(), caller);
            asked.borrow_mut().push((kind, about.to_owned()));
            match kind {
                3 if !problem.is_empty() => Some([problem.as_bytes(), &[0]].concat()),
                _ => says(kind, &next, &new),
            }
        })
    };
    let refused = update("no state");
    assert_eq!(outcomes(&refused), home("pending: the merged screen fails the checks: no state"));
    let merged = new.replace("one", "uno");
    let order = [(1, "home"), (2, "home"), (3, &*merged), (1, "home")];
    assert_eq!(asked.take(), order.map(|(kind, about)| (kind, about.to_owned())));
    for op in ["requested", "failed"] {
        folder.run(op, &[("reason", text("r")), ("base", base("101"))]).unwrap();
    }
    assert_eq!(outcomes(&update("")), home("failed: r"));
    folder.run("waiting", &[("base", base("101"))]).unwrap();
    assert_eq!(outcomes(&update("")), home("reapplied"));
    assert_eq!(folder.read(&[("base", base("101"))]).unwrap(), merged);
    asked.take();
    assert_eq!(outcomes(&update("")), home("current"));
    assert_eq!(asked.take(), [(1, "home".to_owned())], "no source is read for a change that is settled");
}

/// The record names the source that a text was merged with, so an update that arrives during the check is no base.
#[test]
fn nothing_is_written_when_the_screen_moves_on_while_its_change_is_checked() {
    let (next, later) = (base("101"), base("102"));
    let (new, newer) = (BASE.replace("five", "cinque"), BASE.replace("five", "fem"));
    let changed = "skipped: the screen changed while it was being checked; nothing was written, try again";
    for (meanwhile, outcome) in [
        ("an update", changed),
        ("a lock", "skipped: locked screen"),
        ("silence", changed),
        ("an edit", changed),
        ("an edit of the new screen", "current"),
        ("a failure", "failed: too late"),
    ] {
        let folder = Folder::new();
        folder.write(&BASE.replace("one", "uno"));
        folder.follow(&next, &BASE.replace("one", "een"));
        let (left, is_checked) = (RefCell::new(folder.files()), Cell::new(false));
        let edit = |op: &str, more: &[(&str, Value)]| {
            folder.run(op, more).unwrap();
            left.replace(folder.files());
        };
        let again = ("source", text(&BASE.replace("one", "again")));
        let answer = folder.ask("follow", &|kind, _| {
            if kind == 3 {
                is_checked.set(true);
                match meanwhile {
                    "an edit" => edit("write", &[again.clone()]),
                    "an edit of the new screen" => edit("write", &[again.clone(), ("base", next.clone())]),
                    "a failure" => edit("failed", &[("reason", text("too late"))]),
                    _ => {}
                }
            }
            match (kind, is_checked.get(), meanwhile) {
                (1, true, "an update") => Some(state(false, &later)),
                (1, true, "a lock") => Some(state(true, &next)),
                (1, true, "silence") => None,
                _ => says(kind, &next, &new),
            }
        });
        assert_eq!(outcomes(&answer), home(outcome), "{meanwhile}");
        assert_eq!(folder.files(), left.take(), "{meanwhile}");
        if meanwhile == "an update" {
            assert_eq!(folder.follow(&later, &newer), home("reapplied"));
            let record = folder.record("home").unwrap();
            assert_eq!((record.base.unwrap().build, record.base_source), ("102".to_owned(), sha256_text(&newer)));
            assert_eq!(folder.read(&[("base", later.clone())]).unwrap(), newer.replace("one", "uno"));
        }
    }
}

#[test]
fn a_screen_that_the_app_cannot_answer_about_does_not_stop_the_others() {
    let folder = Folder::new();
    for id in ["a.other", "b.broken", "c.without", "d.source", "e.conflict", "f.good"] {
        let request = ("request", text(&format!("wish of {id}")));
        folder.run("write", &[("id", text(id)), ("source", text(&BASE.replace("one", "uno"))), request]).unwrap();
    }
    let next = base("101");
    let app = |kind: u32, about: &str| match (kind, about) {
        (1, "a.other") => None,
        (1, "b.broken") => Some(b"{\"base\":{}}".to_vec()),
        (2, "c.without") => Some([BASE.as_bytes(), &[0]].concat()),
        (2, "d.source") => None,
        (2, "e.conflict") => says(kind, &next, &BASE.replace("one", "een")),
        _ => says(kind, &next, &BASE.replace("five", "cinque")),
    };
    let answer = folder.ask("follow", &app);
    let conflict = "the change conflicts with 1 part of the new screen";
    let expected = [
        ("c.without", "pending: this app has no screen c.without".to_owned()),
        ("d.source", "pending: the new screen's source is not available yet".to_owned()),
        ("e.conflict", format!("pending: {conflict}")),
        ("f.good", "reapplied".to_owned()),
    ];
    assert_eq!(outcomes(&answer), expected.map(|(id, outcome)| (id.to_owned(), outcome)).into());
    let due = |answer: &Record| {
        let due = answer.get("due").and_then(Value::as_list).unwrap().iter().map(|change| {
            let field = |name| change.as_record().unwrap().get(name).and_then(Value::as_str).unwrap().to_owned();
            [field("id"), field("request"), field("reason")]
        });
        due.collect::<Vec<_>>()
    };
    let without = ["c.without", "wish of c.without", "this app has no screen c.without"].map(str::to_owned);
    let conflicting = ["e.conflict", "wish of e.conflict", conflict].map(str::to_owned);
    assert_eq!(due(&answer), [without.clone(), conflicting], "a missing source is waited for");
    folder.run("requested", &[("id", text("e.conflict"))]).unwrap();
    assert_eq!(due(&folder.ask("follow", &app)), [without], "nobody is asked twice");
    let stale = folder.ask("stale", &app);
    assert_eq!(stale.get("ids"), Some(&Value::list(["c.without", "d.source", "e.conflict"].map(text).into())));
}

#[test]
fn the_key_appears_in_no_answer() {
    let folder = Folder::new();
    let secret = base64(&KEY);
    let hex: String = KEY.iter().map(|byte| format!("{byte:02x}")).collect();
    let none = [("key", Value::Null), ("source", text("Text(1)"))];
    assert_eq!(folder.run("write", &none).unwrap_err(), "no signing key");
    assert!(folder.files().is_empty());
    let answers = [
        folder.run("write", &[("source", text("Text(1)"))]),
        folder.run("undo", &[]),
        folder.run("goto", &[("count", Value::Int(9))]),
        folder.run("undo", &[("checked", text("0"))]),
        folder.run("nonsense", &[]),
        folder.read(&[]).map(|source| Record::from_pairs([("source".into(), text(&source))])),
        Ok(folder.ask("report", &|kind, _| says(kind, &base("100"), BASE))),
        Ok(folder.ask("follow", &|kind, _| says(kind, &base("101"), BASE))),
        folder.about("signature", "home.loom", b"Text(1)"),
        folder.about("check", "home.loom", b"Text(2)"),
    ];
    for answer in answers {
        let mut shown = answer.clone().err().unwrap_or_default();
        if let Ok(record) = answer {
            json::write_value(&Value::Record(record), &mut shown);
        }
        assert!(!shown.contains(&secret) && !shown.contains(&hex), "{shown}");
    }
}

/// A folder as the Swift code wrote it: two edits of a screen, components and a change that waits.
#[test]
fn a_folder_written_by_the_swift_code_still_moves() {
    let files = json::read(include_bytes!("fixtures/changed_screens.json"), 1 << 10, 4, true).unwrap();
    let folder = Folder::new();
    for (name, data) in files.as_record().unwrap().iter() {
        let data = loom_wire_bytes::decode_base64(data.as_str().unwrap().as_bytes()).unwrap();
        fs::write(folder.0.join(&**name), data).unwrap();
    }
    let key: Vec<u8> = (0..32).collect();
    let mut build = base("100").as_record().unwrap().clone();
    for (name, value) in [("flavour", "beta"), ("abi", &*"a".repeat(64)), ("screen", "s1")] {
        build.set(name, text(value));
    }
    let of_app = [("key", text(&base64(&key))), ("base", Value::Record(build)), ("id", text("home.main"))];
    let first = folder.run("undo", &of_app).unwrap();
    assert_eq!(first.get("version"), Some(&Value::Int(1)));
    assert_eq!(version(&folder.step("undo", &of_app).unwrap()), 1);
}

const REGULAR: &str = "expected a regular Loom source file of at most 1 MiB";

impl Folder {
    fn read(&self, more: &[(&str, Value)]) -> Result<String, String> {
        self.run("read", more).map(|answer| answer.get("source").unwrap().as_str().unwrap().to_owned())
    }

    fn put(&self, name: &str, data: &[u8]) {
        fs::write(self.0.join(name), data).unwrap();
    }

    /// A file as the app would have signed it.
    fn sign(&self, name: &str, data: &[u8]) {
        self.put(name, data);
        self.put(&format!("{name}.sig"), &encode(&mac(&KEY, name, data)));
    }

    fn about(&self, op: &str, name: &str, data: &[u8]) -> Result<Record, String> {
        self.run(op, &[("path", text(self.0.join(name).to_str().unwrap())), ("data", text(&base64(data)))])
    }
}

fn components() -> [(&'static str, Value); 2] {
    [("id", Value::Null), ("components", Value::Bool(true))]
}

#[test]
fn a_changed_screen_is_read_only_with_the_signature_of_its_bytes() {
    let folder = Folder::new();
    folder.write("Text(\"mine\")");
    assert_eq!(folder.read(&[]).unwrap(), "Text(\"mine\")");
    let good = folder.files();
    let foreign = encode(&mac(&[8; 32], "home.loom", b"Text(\"mine\")"));
    let of_another_file = encode(&mac(&KEY, "news.loom", b"Text(\"mine\")"));
    for sidecar in [&foreign[..], &of_another_file, b"", b"\n", b"zz", &good["home.loom.record.sig"]] {
        folder.put("home.loom.sig", sidecar);
        assert_eq!(folder.read(&[]).unwrap_err(), "signature does not match", "{sidecar:?}");
    }
    folder.restore(&good);
    folder.put("home.loom", b"Text(\"other\")");
    assert_eq!(folder.read(&[]).unwrap_err(), "signature does not match");
    folder.restore(&good);
    assert_eq!(folder.read(&[("key", Value::Null)]).unwrap_err(), "no signing key");
    assert_eq!(folder.read(&[("key", text(&base64(&[7; 31])))]).unwrap_err(), "no signing key");
    fs::remove_file(folder.0.join("home.loom.sig")).unwrap();
    assert_eq!(folder.read(&[]).unwrap_err(), "not signed");
    assert_eq!(folder.read(&[("signed", Value::Bool(false)), ("key", Value::Null)]).unwrap(), "Text(\"mine\")");
}

#[test]
fn a_file_that_is_no_source_of_the_screen_is_not_read() {
    let folder = Folder::new();
    let unversioned = [("base", Value::Null)];
    folder.sign("home.loom", &vec![b' '; 1 << 20]);
    assert_eq!(folder.read(&unversioned).unwrap().len(), 1 << 20);
    folder.sign("home.loom", &vec![b' '; (1 << 20) + 1]);
    assert_eq!(folder.read(&unversioned).unwrap_err(), REGULAR);
    folder.sign("home.loom", &[0xff, 0xfe]);
    assert!(folder.read(&unversioned).unwrap_err().contains("UTF-8"));
    fs::remove_file(folder.0.join("home.loom")).unwrap();
    assert_eq!(folder.read(&unversioned).unwrap_err(), "home has no change");
    fs::create_dir(folder.0.join("home.loom")).unwrap();
    assert_eq!(folder.read(&unversioned).unwrap_err(), REGULAR);
    fs::remove_dir(folder.0.join("home.loom")).unwrap();
    for data in [&b"Text(1)"[..], &vec![b' '; (1 << 20) + 1]] {
        folder.sign("home.loomb", data);
        assert_eq!(folder.read(&unversioned).unwrap_err(), "only .loom source files are accepted");
    }
}

#[cfg(unix)]
#[test]
fn a_link_is_no_changed_screen_no_components_and_no_record() {
    let folder = Folder::new();
    folder.write("Text(1)");
    folder.sign("components.loom", b"Text(1)");
    let names = ["home.loom", "components.loom", "home.loom.record"];
    let elsewhere = Folder::new();
    for name in names {
        fs::rename(folder.0.join(name), elsewhere.0.join(name)).unwrap();
        std::os::unix::fs::symlink(elsewhere.0.join(name), folder.0.join(name)).unwrap();
    }
    assert_eq!(folder.read(&[]).unwrap_err(), REGULAR);
    assert_eq!(folder.read(&components()).unwrap_err(), REGULAR);
    assert_eq!(folder.record("home"), None);
}

#[test]
fn nothing_outside_the_folder_is_read() {
    let outer = Folder::new();
    let folder = Folder(outer.0.join("changes"));
    fs::create_dir(&folder.0).unwrap();
    outer.sign("home.loom", b"Text(1)");
    fs::create_dir(folder.0.join("deep")).unwrap();
    folder.sign("deep/home.loom", b"Text(1)");
    for id in ["../home", "deep/home", "/home", "..", "", "deep/../../home"] {
        assert!(folder.read(&[("id", text(id)), ("base", Value::Null)]).is_err(), "{id}");
        assert_eq!(folder.record(id), None, "{id}");
    }
    assert_eq!(folder.read(&[("id", text("components"))]).unwrap_err(), "bad screen id");
}

#[test]
fn a_change_of_another_screen_or_version_is_not_read() {
    let folder = Folder::new();
    folder.write("Text(1)");
    let good = folder.files();
    assert_eq!(folder.read(&[("locked", Value::Bool(true))]).unwrap_err(), "home has no change");
    let old = folder.read(&[("base", base("101"))]).unwrap_err();
    assert!(old.starts_with("outdated: the change was made for "), "{old}");

    folder.sign("news.loom", b"Text(1)");
    let news = [("id", text("news"))];
    let unknown = "outdated: the change has no version record, so its base is unknown";
    assert_eq!(folder.read(&news).unwrap_err(), unknown);
    folder.sign("news.loom.record", &good["home.loom.record"]);
    assert_eq!(folder.record("news"), None, "the record names another screen");
    assert_eq!(folder.read(&news).unwrap_err(), unknown);

    folder.sign("home.loom", b"Text(2)");
    let copy = "outdated: the change record belongs to another copy of the screen";
    assert_eq!(folder.read(&[]).unwrap_err(), copy);
    folder.restore(&good);
    folder.put("home.loom.record.sig", b"");
    assert_eq!(folder.record("home"), None);
    assert_eq!(folder.read(&[]).unwrap_err(), unknown);
    folder.restore(&good);
    assert_eq!(folder.record("home").unwrap().encoded().unwrap(), good["home.loom.record"]);
    folder.follow(&base("101"), &BASE.replace("one", "een"));
    let waiting = folder.read(&[("base", base("101"))]).unwrap_err();
    assert!(waiting.starts_with("outdated: the change is waiting to be redone ("), "{waiting}");
}

#[test]
fn components_are_read_with_their_signature_and_need_no_record() {
    let folder = Folder::new();
    assert_eq!(folder.read(&components()).unwrap_err(), REGULAR);
    folder.sign("components.loom", b"component A { Text(1) }");
    assert_eq!(folder.read(&components()).unwrap(), "component A { Text(1) }");
    folder.put("components.loom", b"component A { Text(2) }");
    assert_eq!(folder.read(&components()).unwrap_err(), "signature does not match");
    folder.sign("components.loom", &vec![b' '; (1 << 20) + 1]);
    assert_eq!(folder.read(&components()).unwrap_err(), REGULAR);
}

/// The caller goes on with the bytes that it sent, so the file on disk must not decide.
#[test]
fn a_module_is_checked_by_the_bytes_that_are_used() {
    let folder = Folder::new();
    folder.sign("parts.loom", b"Text(1)");
    assert!(folder.about("check", "parts.loom", b"Text(1)").is_ok());
    assert_eq!(folder.about("check", "parts.loom", b"Text(2)").unwrap_err(), "signature does not match");
    folder.put("parts.loom", b"Text(2)");
    assert!(folder.about("check", "parts.loom", b"Text(1)").is_ok(), "the file is not read again");
    assert_eq!(folder.about("check", "parts.loom", b"Text(2)").unwrap_err(), "signature does not match");
    fs::remove_file(folder.0.join("parts.loom")).unwrap();
    assert!(folder.about("check", "parts.loom", b"Text(1)").is_ok());
    let says = |name: &str, data: &[u8]| folder.about("signature", name, data).unwrap().get("signature").cloned();
    assert_eq!(says("parts.loom", b"Text(1)"), Some(text("signed")));
    assert_eq!(says("parts.loom", b"Text(2)"), Some(text("mismatch")));
    assert_eq!(says("other.loom", b"Text(1)"), Some(text("unsigned")));
    folder.put("other.loom.sig", b"");
    assert_eq!(folder.about("check", "other.loom", b"Text(1)").unwrap_err(), "signature does not match");
    fs::remove_file(folder.0.join("other.loom.sig")).unwrap();
    assert_eq!(folder.about("check", "other.loom", b"Text(1)").unwrap_err(), "not signed");
    folder.sign("parts.txt", b"Text(1)");
    assert_eq!(folder.about("check", "parts.txt", b"Text(1)").unwrap_err(), "only .loom source files are accepted");
    let broken = [("path", text(folder.0.join("parts.loom").to_str().unwrap())), ("data", text("!"))];
    assert!(folder.run("check", &broken).is_err());
}

fn reported(history: &Record, field: &str) -> Vec<Value> {
    let versions = history.get("report").and_then(Value::as_record).and_then(|report| report.get("versions"));
    let versions = versions.and_then(Value::as_list).unwrap();
    versions.iter().map(|version| version.as_record().unwrap().get(field).unwrap().clone()).collect()
}

fn current(folder: &Folder) -> Value {
    let history = folder.run("history", &[]).unwrap();
    history.get("report").and_then(Value::as_record).unwrap().get("current").unwrap().clone()
}

fn difference(answer: &Record) -> &str {
    answer.get("diff").and_then(Value::as_str).unwrap()
}

#[test]
fn the_versions_of_a_screen_are_answered_with_their_texts() {
    let folder = Folder::new();
    let (one, two) = (BASE.replace("one", "uno"), BASE.replace("one", "eins"));
    for (source, request) in [(&one, "translate one"), (&two, "in German")] {
        folder.run("write", &[("source", text(source)), ("request", text(request))]).unwrap();
    }
    let undone = folder.step("undo", &[]).unwrap();
    assert!(difference(&undone).contains("-Text(\"eins\")\n+Text(\"uno\")\n"), "{undone:?}");
    let before = folder.files();
    let history = folder.run("history", &[]).unwrap();
    assert_eq!(folder.files(), before, "reading changes nothing");
    assert_eq!(current(&folder), Value::Int(1));
    assert_eq!(reported(&history, "version"), [0, 1, 2].map(Value::Int));
    assert_eq!(reported(&history, "request"), ["", "translate one", "in German"].map(text));
    assert_eq!(reported(&history, "summary"), ["Original", "Changed 1 line", "Changed 1 line"].map(text));
    assert_eq!(reported(&history, "date"), ["2023-11-14T22:13:20Z"; 3].map(text));
    assert_eq!(history.get("sources"), Some(&Value::list(vec![text(&one), text(&two)])));
}

#[test]
fn a_history_of_another_program_is_refused_until_the_screen_is_reverted() {
    let folder = Folder::new();
    assert_eq!(reported(&folder.run("history", &[]).unwrap(), "version"), [Value::Int(0)]);
    folder.write(&BASE.replace("one", "1"));
    let own = folder.files()["home.loom.history"].clone();
    let refused = |more: &[(&str, Value)]| folder.run("history", more).unwrap_err();
    folder.sign("news.loom.history", &own);
    assert_eq!(refused(&[("id", text("news"))]), "the change history belongs to another screen");
    folder.put("home.loom.history", &own[1..]);
    assert_eq!(refused(&[]), "the change history of home failed its signature check");
    assert_eq!(folder.run("undo", &[]).unwrap_err(), "the change history of home failed its signature check");
    folder.sign("home.loom.history", b"{}");
    assert_eq!(refused(&[]), "not a Loom change history");
    fs::remove_file(folder.0.join("home.loom.history.sig")).unwrap();
    assert_eq!(refused(&[]), "the change history of home is not signed");
    for id in ["../home", "", "components"] {
        assert_eq!(refused(&[("id", text(id))]), "bad screen id", "{id}");
    }
    assert_eq!(version(&folder.run("remove", &[]).unwrap()), 0);
    assert_eq!(reported(&folder.run("history", &[]).unwrap(), "version"), [Value::Int(0)]);
}

#[test]
fn reverting_tells_what_it_took_away() {
    let folder = Folder::new();
    folder.write(&BASE.replace("one", "1"));
    folder.run("remove", &[]).unwrap();
    let outside = [("source", text(&BASE.replace("one", "uno"))), ("noted", Value::Bool(false))];
    folder.run("write", &outside).unwrap();
    let reverted = folder.run("remove", &[]).unwrap();
    assert!(difference(&reverted).contains("-Text(\"uno\")\n+Text(\"one\")\n"), "{reverted:?}");
    assert!(!folder.0.join("home.loom").exists());
}

#[test]
fn a_change_that_followed_an_update_keeps_its_version_and_still_moves() {
    let folder = Folder::new();
    let one = BASE.replace("one", "1");
    folder.write(&one);
    folder.write(&one.replace("two", "2"));
    let new = format!("{BASE}Text(\"six\")\n");
    let update = [("base", base("101")), ("base source", text(&new))];
    let shows = |words: [&str; 3]| {
        let source = folder.read(&update).unwrap();
        assert!(words.iter().all(|word| source.contains(&format!("Text(\"{word}\")"))), "{source}");
    };
    assert_eq!(folder.follow(&base("101"), &new), home("reapplied"));
    shows(["1", "2", "six"]);
    assert_eq!(current(&folder), Value::Int(2));
    assert_eq!(version(&folder.step("undo", &update).unwrap()), 1);
    shows(["1", "two", "six"]);
    assert_eq!(version(&folder.step("redo", &update).unwrap()), 2);
    shows(["1", "2", "six"]);
}

#[test]
fn a_change_of_thousands_of_lines_follows_an_update() {
    let folder = Folder::new();
    let padding: String = (0..2_200).map(|line| format!("// original line {line}\n")).collect();
    let old = format!("{BASE}{padding}");
    let customized = |text: &str| text.replace("// original", "// customized");
    folder.run("write", &[("source", text(&customized(&old))), ("base source", text(&old))]).unwrap();
    let new = old.replace("one", "uno");
    assert_eq!(folder.follow(&base("101"), &new), home("reapplied"));
    assert_eq!(folder.read(&[("base", base("101"))]).unwrap(), customized(&new));
}

#[test]
fn a_waiting_change_is_answered_with_its_request_its_reason_and_its_base() {
    let folder = Folder::new();
    folder.run("write", &[("source", text(&BASE.replace("one", "1"))), ("request", text("wider"))]).unwrap();
    let conflict = "the change conflicts with 1 part of the new screen";
    assert_eq!(folder.follow(&base("101"), &BASE.replace("one", "uno")), home(&format!("pending: {conflict}")));
    folder.run("requested", &[]).unwrap();
    let record = folder.record("home").unwrap();
    for part in [record.json(), record.report()] {
        assert_eq!(part.get("id"), Some(&text("home")));
        assert_eq!(part.get("state"), Some(&text("pending")));
        assert_eq!(part.get("request"), Some(&text("wider")));
        assert_eq!(part.get("reason"), Some(&text(conflict)));
        let base = part.get("base").and_then(Value::as_record).unwrap();
        assert_eq!((base.get("build"), base.get("revision")), (Some(&text("100")), Some(&Value::Int(3))));
    }
    assert_eq!(record.json().get("attempts"), Some(&Value::Int(1)));
    assert_eq!(record.json().get("redoRequested"), Some(&Value::Double(1_700_000_000.25)));
    assert_eq!(record.report().get("redoAttempts"), Some(&Value::Int(1)));
    assert_eq!(record.report().get("changed"), Some(&text("2023-11-14T22:13:20Z")));
}

#[test]
fn a_change_that_is_not_shown_is_reported_with_its_difference_or_its_whole_text() {
    let folder = Folder::new();
    let (next, changed) = (base("101"), BASE.replace("one", "1"));
    let pending = || {
        let answer = folder.ask("pending", &|kind, _| says(kind, &next, BASE));
        answer.get("changes").and_then(Value::as_list).unwrap().to_vec()
    };
    let part = |changes: &[Value], name: &str| changes[0].as_record().unwrap().get(name).cloned();
    folder.write(&changed);
    assert!(pending().is_empty(), "the change is shown");
    folder.follow(&next, &BASE.replace("one", "uno"));
    let waiting = pending();
    assert_eq!(waiting.len(), 1);
    for (name, value) in folder.record("home").unwrap().report().iter() {
        assert_eq!(part(&waiting, name).as_ref(), Some(value), "{name}");
    }
    let now = part(&waiting, "baseNow").unwrap();
    assert_eq!(now.as_record().unwrap().get("build"), Some(&text("101")));
    let Some(Value::String(diff)) = part(&waiting, "diff") else { panic!("{waiting:?}") };
    assert!(diff.contains("+Text(\"1\")") && diff.contains("-Text(\"one\")"), "{diff}");
    assert_eq!(part(&waiting, "previousSource"), None);
    folder.run("failed", &[("reason", text("no title"))]).unwrap();
    assert_eq!(part(&pending(), "reason"), Some(text("no title")));
    folder.sign("home.loom.record", b"{}");
    assert!(pending().is_empty(), "there is no record");

    let unknown = [("source", text(&changed)), ("base source", Value::Null)];
    folder.run("write", &unknown).unwrap();
    folder.follow(&next, BASE);
    assert_eq!(part(&pending(), "previousSource"), Some(text(&changed)));
    fs::remove_file(folder.0.join("home.loom.sig")).unwrap();
    assert_eq!(part(&pending(), "previousSource"), Some(text(&changed)), "the text is read, not used");
    folder.sign("home.loom", format!("\u{feff}{changed}").as_bytes());
    assert_eq!(part(&pending(), "previousSource"), Some(text(&changed)), "without its mark");
    #[cfg(unix)]
    {
        let elsewhere = Folder::new();
        fs::rename(folder.0.join("home.loom"), elsewhere.0.join("home.loom")).unwrap();
        std::os::unix::fs::symlink(elsewhere.0.join("home.loom"), folder.0.join("home.loom")).unwrap();
        assert!(pending().is_empty(), "a link leaves the folder");
    }
}

#[test]
fn the_report_names_the_version_of_the_app_and_every_change() {
    let folder = Folder::new();
    let untracked = folder.ask("report", &|_, _| Some(state(false, &Value::Null)));
    assert_eq!(untracked, object(vec![("tracked", Value::Bool(false))]));
    folder.sign("a.loom", b"Text(1)");
    folder.write("Text(1)");
    let report = |locked: bool, build: &str| {
        folder.ask("report", &|_, id| {
            Some(state(locked && !id.is_empty(), &base(if id == "home" { build } else { "100" })))
        })
    };
    let shown = report(false, "100");
    let header = ["flavour", "build", "loomRevision", "abi"].map(|name| shown.get(name).unwrap().clone());
    assert_eq!(header, [text("app"), text("100"), Value::Int(3), text("a")]);
    let changes = |report: &Record| {
        let changes = report.get("changes").and_then(Value::as_list).unwrap();
        changes.iter().map(|change| change.as_record().unwrap().clone()).collect::<Vec<_>>()
    };
    let [unknown, home] = changes(&shown).try_into().unwrap();
    for (name, value) in [("id", "a"), ("state", "pending"), ("base", "unknown")] {
        assert_eq!(unknown.get(name), Some(&text(value)));
    }
    assert_eq!(unknown.get("reason"), Some(&text("made before versions were recorded")));
    for (name, value) in folder.record("home").unwrap().report().iter() {
        assert_eq!(home.get(name), Some(value), "{name}");
    }
    let is_shown =
        |report: Record| changes(&report).iter().map(|change| change.get("shown").unwrap().clone()).collect();
    assert_eq!(Value::list(is_shown(shown)), Value::list([false, true].map(Value::Bool).into()));
    for hidden in [report(true, "100"), report(false, "101")] {
        assert_eq!(Value::list(is_shown(hidden)), Value::list([false, false].map(Value::Bool).into()));
    }
    let now = changes(&report(false, "101"))[1].get("baseNow").cloned().unwrap();
    assert_eq!(now.as_record().unwrap().get("build"), Some(&text("101")));
}

#[test]
fn components_are_answered_with_their_names_and_the_constants_they_replace() {
    let source = "let gap = 3\r\nlet gap = 7\nlet mine = 1\nlet = 2\nlet a b = 3\nlet none =\n\
                  component Pill(label) { Text(label) }\ncomponent Badge(component) {\n    \
                  ForEach(component) { component in Text(\"component Other\") }\n}\n";
    let folder = Folder::new();
    let names = |names: &[&str]| Value::list(names.iter().map(|name| text(name)).collect());
    let declared = |source: &str| folder.run("declared", &[("source", text(source))]).unwrap();
    let constants = |source: &str, prelude: &str| {
        let answer = folder.run("overridden", &[("source", text(source)), ("prelude", text(prelude))]).unwrap();
        answer.get("constants").unwrap().clone()
    };
    assert_eq!(declared(source).get("components"), Some(&names(&["Pill", "Badge"])));
    assert_eq!(declared(source).get("constants"), Some(&names(&["gap", "gap", "mine"])));
    let replaced = json::parse(r#"[{"name":"gap","value":"1","user":"7"},{"name":"pad","value":"2"}]"#).unwrap();
    assert_eq!(constants(source, "let gap = 1\nlet pad = 2\n"), replaced);
    let marked = json::parse(r#"[{"name":"gap","value":"1","user":"3"}]"#).unwrap();
    assert_eq!(constants("\u{feff}let gap = 3", "let gap = 1"), marked);
    for (name, other) in [("край", "краи\u{306}"), ("краи\u{306}", "край")] {
        let source = format!("let {name} = 3");
        assert_eq!(declared(&source).get("constants"), Some(&names(&[name])));
        let replaced = json::parse(&format!(r#"[{{"name":"{other}","value":"1","user":"3"}}]"#)).unwrap();
        assert_eq!(constants(&source, &format!("let {other} = 1")), replaced);
    }
    assert!(declared("").iter().all(|(_, value)| *value == names(&[])));
    assert_eq!(constants("", ""), names(&[]));
}

#[test]
fn the_changed_screens_that_have_to_follow_the_app_are_listed() {
    let folder = Folder::new();
    let stale = |locked: bool, base: &Value| {
        let answer = folder.ask("stale", &|kind, _| (kind == 1).then(|| state(locked, base)));
        answer.get("ids").and_then(Value::as_list).unwrap().to_vec()
    };
    let (now, next) = (base("100"), base("101"));
    assert!(stale(false, &next).is_empty(), "there is no change");
    folder.write("Text(1)");
    folder.sign("components.loom", b"let pad = 1");
    folder.sign("home.default.loom", b"Text(1)");
    assert!(stale(false, &now).is_empty());
    assert!(stale(false, &Value::Null).is_empty(), "versions are not tracked");
    assert_eq!(stale(false, &next), [text("home")]);
    assert!(stale(true, &next).is_empty());
    folder.sign("a.loom", b"Text(1)");
    assert_eq!(stale(false, &now), [text("a")], "its base is unknown");
    folder.sign("home.loom", b"Text(2)");
    assert_eq!(stale(false, &now), ["a", "home"].map(text), "the record is of another text");
}

/// The app follows an update on a queue, whose threads have small stacks.
#[test]
fn a_record_of_many_levels_is_read_for_a_caller_with_a_small_stack() {
    let folder = Folder::new();
    folder.write("Text(1)");
    folder.sign("home.loom.record", format!("{}{}", "[".repeat(511), "]".repeat(511)).as_bytes());
    let count = || {
        let answer = folder.ask("stale", &|kind, _| says(kind, &base("100"), BASE));
        answer.get("ids").and_then(Value::as_list).unwrap().len()
    };
    let count = std::thread::scope(|scope| {
        std::thread::Builder::new().stack_size(256 << 10).spawn_scoped(scope, count).unwrap().join().unwrap()
    });
    assert_eq!(count, 1);
}

/// The hash of each screen and the files that the app follows.
fn scanned(folder: &Folder) -> (BTreeMap<String, Value>, Vec<Value>) {
    let answer = folder.run("scan", &[]).unwrap();
    let screens = answer.get("screens").and_then(Value::as_record).unwrap();
    let screens = screens.iter().map(|(id, stamp)| (id.to_string(), stamp.clone())).collect();
    (screens, answer.get("files").and_then(Value::as_list).unwrap().to_vec())
}

#[test]
fn a_screen_has_another_hash_when_any_of_its_files_changes() {
    let folder = Folder::new();
    assert_eq!(scanned(&folder), (BTreeMap::new(), vec![]));
    folder.write("Text(1)");
    folder.sign("components.loom", b"let pad = 1");
    let (first, files) = scanned(&folder);
    assert_eq!(first.keys().collect::<Vec<_>>(), ["components", "home"]);
    let followed = [
        "components.loom",
        "components.loom.sig",
        "home.loom",
        "home.loom.record",
        "home.loom.record.sig",
        "home.loom.sig",
    ];
    assert_eq!(files, followed.map(text), "the history is not among them");
    for name in ["home.default.loom", ".home.loom.swp", "notes.txt"] {
        fs::write(folder.0.join(name), "Text(3)").unwrap();
    }
    assert_eq!(scanned(&folder), (first.clone(), files), "nothing that a screen shows has changed");
    let kept = folder.files();
    for name in followed {
        let id = name.split('.').next().unwrap();
        let changed = |now: &BTreeMap<String, Value>| {
            first.keys().filter(|id| now.get(*id) != first.get(*id)).cloned().collect::<Vec<_>>()
        };
        fs::write(folder.0.join(name), "other").unwrap();
        assert_eq!(changed(&scanned(&folder).0), [id], "{name} has other bytes");
        fs::remove_file(folder.0.join(name)).unwrap();
        assert_eq!(changed(&scanned(&folder).0), [id], "{name} is gone");
        folder.restore(&kept);
        assert_eq!(scanned(&folder).0, first);
    }
}

#[test]
fn every_changed_screen_is_listed_and_the_first_sixty_four_follow_an_update() {
    let folder = Folder::new();
    let names: Vec<String> = (100..170).map(|number| format!("row.{number}")).collect();
    for name in names.iter().rev() {
        fs::write(folder.0.join(format!("{name}.loom")), "Text(1)").unwrap();
    }
    for name in ["components.loom", "row.default.loom", "row.200.loomb", "row.200.loom.sig", "bad id.loom"] {
        fs::write(folder.0.join(name), "Text(1)").unwrap();
    }
    let listed = |answer: Record| answer.get("ids").unwrap().clone();
    let expected: Vec<Value> = names.iter().map(|name| text(name)).collect();
    let following = folder.ask("stale", &|_, _| Some(state(false, &base("100"))));
    assert_eq!(listed(following), Value::list(expected[..64].to_vec()));
    assert_eq!(listed(folder.run("changed", &components()).unwrap()), Value::list(expected));
}

fn compared(before: &str, after: &str, limit: Value) -> Result<Record, String> {
    let texts = [("before", before), ("after", after), ("name", "home.loom"), ("op", "diff")];
    let mut fields = Record::from_pairs(texts.map(|(name, value)| (name.into(), text(value))));
    fields.set("limit", limit);
    let mut request = String::new();
    json::write_value(&Value::Record(fields), &mut request);
    change(json::read(request.as_bytes(), 2_000_032, 52, true).unwrap().as_record().unwrap())
}

#[test]
fn the_difference_of_two_texts_ends_with_how_many_more_lines_there_are() {
    let whole = compared(BASE, &BASE.replace("one", "1"), Value::Null).unwrap();
    let hunk = "@@ -1,4 +1,4 @@\n-Text(\"one\")\n+Text(\"1\")\n Text(\"two\")\n Text(\"three\")\n Text(\"four\")\n";
    assert_eq!(difference(&whole), format!("--- a/home.loom\n+++ b/home.loom\n{hunk}"));
    assert_eq!(difference(&compared(BASE, BASE, Value::Int(80)).unwrap()), "");
    let old: String = (1..=200).map(|line| format!("Text(\"{line}\")\r\n")).collect();
    let cut = compared(&old, &old.replace("Text", "Label"), Value::Int(80)).unwrap();
    assert!(difference(&cut).ends_with("\n-Text(\"77\")\r\n… 325 more diff lines"), "{cut:?}");
    assert_eq!(difference(&cut).split('\n').count(), 81);
    assert!(change(&Record::from_pairs([("op".into(), text("diff"))])).is_err());
}

#[test]
fn two_texts_too_large_to_compare_line_by_line_differ_as_a_whole() {
    let [old, new] = ["a", "b"].map(|letter| format!("{}\n", letter.repeat(19)).repeat(52_000));
    let cut = compared(&old, &new, Value::Int(80)).unwrap();
    let start = format!("--- a/home.loom\n+++ b/home.loom\n@@ -1,52001 +1,52001 @@\n-{}\n", "a".repeat(19));
    assert!(difference(&cut).starts_with(&start));
    assert!(difference(&cut).ends_with("\n… 103925 more diff lines"));
}

#[test]
fn reverse_rejects_overflowing_hunk_starts() {
    let old_min = "@@ --9223372036854775808,1 +1,1 @@\n-a\n+b\n";
    let new_min = "@@ -1,1 +-9223372036854775808,1 @@\n-a\n+b\n";
    assert_eq!(loom_compiler::changes::merge::reverse(old_min, "b"), None);
    assert_eq!(loom_compiler::changes::merge::reverse(new_min, "b"), None);
    assert_eq!(
        loom_compiler::changes::merge::reverse("@@ -1,1 +1,1 @@\n-a\n+b\n", "b").as_deref(),
        Some("a")
    );
}
