#![forbid(unsafe_code)]

use loom_compiler::Record;
use loom_compiler::{Options, Value, compile, libraries::Libraries};
use loom_runtime::{
    binary::DecodeProfile,
    document::decode,
    model::Trust,
    session::{Event, Session},
};
use loom_tools::runner::values::{export, with_inputs};

fn bytecode(source: &str) -> Vec<u8> {
    let options = Options {
        trust: loom_compiler::Trust::App,
        prelude: None,
        libraries: &Libraries::standard(),
        resolver: None,
        source_id: None,
        lints: false,
        pixels: false,
    };
    compile(source, &options).unwrap().document.encoded().unwrap()
}

fn answer(builtin: &str, argument: &Value) -> Value {
    let bytes = bytecode(&format!(
        r#"state answer = nil
on run(argument) {{ answer = {builtin}(argument) }}
Text("x")"#
    ));
    let mut page = Session::open(decode(&bytes, DecodeProfile::Bundled).unwrap(), Trust::App).unwrap();
    assert_eq!(page.trust(), Trust::App);
    with_inputs(&[argument], |args| {
        page.step(&[Event::Handler("run", args)]).unwrap();
        export(page.values(), page.state()[0])
    })
    .unwrap()
}

fn encode(items: Vec<Value>) -> Value {
    answer("jsonEncode", &Value::list(items))
}

fn writes(items: Vec<Value>, expected: &str) {
    let written = encode(items.clone());
    assert_eq!(written.as_str(), Some(expected));
    assert_eq!(answer("jsonParse", &written), Value::list(items));
}

#[test]
fn scalar_arrays_count_the_root_and_respect_the_byte_cap() {
    let mut items = vec![Value::Int(0); 8191];
    assert_eq!(encode(items.clone()).as_str().unwrap().len(), 16_383);
    items.push(Value::Null);
    assert_eq!(encode(items), Value::Null);
    let mut numbers = vec![Value::Int(999_999_999_999_999); 4000];
    numbers[..1535].fill(Value::Int(9_999_999_999_999_999));
    assert_eq!(encode(numbers.clone()).as_str().unwrap().len(), 65_536);
    numbers[1535] = Value::Int(9_999_999_999_999_999);
    assert_eq!(encode(numbers), Value::Null);
}

#[test]
fn quotes_separators_and_escaped_slashes_count_towards_the_limit() {
    let encode_last = |text: &str| {
        let mut items = vec![Value::string(""); 31];
        items.push(Value::string(text));
        encode(items)
    };
    let text = "x".repeat(65_536 - 97);
    assert_eq!(encode_last(&text).as_str().unwrap().len(), 65_536);
    assert_eq!(encode_last(&format!("{text}x")), Value::Null);
    assert_eq!(encode_last(&format!("{}/", &text[..text.len() - 1])), Value::Null);
}

#[test]
fn fractions_round_trip_in_their_shortest_decimal_form() {
    let numbers = [19.99, 0.1, -2.675, 1e-7, 0.30000000000000004];
    let price = Record::from_pairs([("price".into(), Value::Double(19.99))]);
    let mut items = vec![Value::Record(price)];
    items.extend(numbers.map(Value::Double));
    let encoded = encode(items);
    let text = encoded.as_str().unwrap();
    assert!(text.starts_with(r#"[{"price":19.99},19.99,0.1,-2.675,"#), "{text}");
    let parsed: Vec<_> = text[1..text.len() - 1]
        .split(',')
        .skip(1)
        .map(|s| s.parse::<f64>().unwrap())
        .collect();
    assert_eq!(parsed, numbers);
    let tiny = encode(vec![Value::Double(1.5e-300)]);
    let text = tiny.as_str().unwrap();
    assert_eq!(text[1..text.len() - 1].parse::<f64>().unwrap(), 1.5e-300);
}

#[test]
fn whole_numbers_keep_every_digit_up_to_their_bounds() {
    let mut numbers = vec![i64::MIN, i64::MAX, 9_007_199_254_740_993, -1, 0];
    for power in (1..19).map(|zeros| 10_i64.pow(zeros)) {
        numbers.extend([power - 1, power, power + 1, 1 - power, -power, -power - 1]);
    }
    let text: String = numbers.iter().map(|number| format!("{number},")).collect();
    let mut items: Vec<_> = numbers.into_iter().map(Value::Int).collect();
    items.extend([Value::Bool(false), Value::Bool(true), Value::Null]);
    writes(items, &format!("[{text}false,true,null]"));
}

#[test]
fn strings_escape_only_quotes_slashes_and_control_characters() {
    let plain: String = (' '..='~').filter(|letter| !r#""/\"#.contains(*letter)).collect();
    let controls: String = ('\0'..' ').collect();
    for (text, written) in [
        ("plain", "plain"),
        (
            &controls,
            concat!(
                r"\u0000\u0001\u0002\u0003\u0004\u0005\u0006\u0007\b\t\n\u000b\f\r\u000e\u000f",
                r"\u0010\u0011\u0012\u0013\u0014\u0015\u0016\u0017\u0018\u0019\u001a\u001b\u001c\u001d\u001e\u001f"
            ),
        ),
        (r"\", r"\\"),
        ("/", r"\/"),
        (r#"""#, r#"\""#),
        ("é", "é"),
        ("e\u{301}", "e\u{301}"),
        ("👩🏽\u{200d}💻", "👩🏽\u{200d}💻"),
    ] {
        let mut items = vec![Value::string("row-42"); 28];
        items.extend([&plain, ""].map(Value::string));
        items.extend([Value::Int(-1), Value::Bool(true), Value::Null, Value::string(text)]);
        let rows = r#""row-42","#.repeat(28);
        writes(items, &format!(r#"[{rows}"{plain}","",-1,true,null,"{written}"]"#));
    }
}

#[test]
fn a_column_of_strings_is_written_whole_or_not_at_all() {
    let column = |count| vec![Value::string("a/b"); count];
    writes(column(8191), &format!(r#"[{}"a\/b"]"#, r#""a\/b","#.repeat(8190)));
    let mut items = column(8191);
    items.push(Value::string(""));
    assert_eq!(encode(items), Value::Null);
    let mut mixed = column(32);
    mixed.extend([Value::Int(3), Value::list(vec![Value::Bool(false)])]);
    writes(mixed, &format!("[{}3,[false]]", r#""a\/b","#.repeat(32)));
}

#[test]
fn records_write_their_keys_in_order_and_infinity_is_refused() {
    let record = Record::from_pairs([("z".into(), Value::string("é")), ("a".into(), Value::string("e\u{301}"))]);
    let numbers: Vec<_> = (0..64).map(Value::Int).collect();
    let text: String = (0..64).map(|number| format!("{number},")).collect();
    let mut items = numbers.clone();
    items.extend([Value::Double(1.25), Value::Record(record), Value::list(vec![Value::Bool(false)])]);
    writes(items, &format!("[{text}1.25,{{\"a\":\"e\u{301}\",\"z\":\"é\"}},[false]]"));
    assert_eq!(encode([numbers, vec![Value::Double(f64::INFINITY)]].concat()), Value::Null);
}
