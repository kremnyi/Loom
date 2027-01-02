use super::*;

type Step<'a> = &'a dyn Fn(&Page);

const AROUND: &str = r#"
    state waiting = false
    on key(name) { emit("around", name) }
    VStack(spacing: 0) {
        VStack(spacing: 0) { Media("one").frame(width: 200, height: 100) }.busy(waiting)
    }.frame(width: 200, height: 100)
"#;
const MIDDLE: &str = r#"
    state waiting = false
    VStack(spacing: 0) {
        VStack(spacing: 0) { Media("two").frame(width: 200, height: 100) }.busy(waiting)
    }.frame(width: 200, height: 100)
"#;
const INSIDE: &str = r#"
    state text = ""
    on key(name) { emit("key", name) }
    VStack(spacing: 0) {
        TextField("In", text: $text).frame(width: 200, height: 30).onChange { emit("typed", newValue) }.onTap { emit("submit") }
        Button("Send") { emit("tap") }.onLongPress { emit("hold") }.frame(width: 200, height: 30)
        Slider(0, min: 0, max: 100).onChange { emit("change") }.frame(width: 200, height: 40)
    }.frame(width: 200, height: 100)
"#;

fn played(is_deep: bool, steps: &[Step<'_>]) -> Vec<String> {
    let heard = Heard::default();
    let (around, _) = film(AROUND, [200., 100.], |index, page| {
        if index == 0 {
            if is_deep {
                let middle = put_inside(page, "one", MIDDLE, &heard, "middle");
                put_inside(&middle, "two", INSIDE, &heard, "inner");
            } else {
                put_inside(page, "one", INSIDE, &heard, "inner");
            }
            return true;
        }
        steps.get(index as usize - 1).inspect(|step| step(page)).is_some()
    });
    [around, heard.take()].concat()
}

fn wait_for(page: &Page, is_waiting: bool) {
    assert!(page.set("waiting", Input::Bool(is_waiting)));
}

#[test]
fn a_busy_inner_page_takes_no_text_and_no_editing_keys() {
    let typed = |waits: bool| {
        played(false, &[
            &|page| click(page, 20., 15.),
            &|page| page.commit("a"),
            &|page| wait_for(page, waits),
            &|page| page.commit("b"),
            &|page| press(page, "backspace"),
            &|page| press(page, "enter"),
            &|page| press(page, "down"),
            &|page| wait_for(page, false),
            &|page| page.commit("c"),
        ])
    };
    let free = typed(false);
    assert!(free.iter().any(|event| event == "inner submit"), "{free:?}");
    assert_eq!(typed(true), [r#"inner typed Text("a")"#, r#"inner typed Text("ac")"#]);
}

#[test]
fn a_busy_inner_page_keeps_escape_as_before() {
    let escaped = |waits: bool| {
        played(false, &[
            &|page| click(page, 20., 15.),
            &|page| wait_for(page, waits),
            &|page| press(page, "escape"),
        ])
    };
    assert_eq!(escaped(true), escaped(false));
}

#[test]
fn a_press_held_on_an_inner_page_that_turns_busy_does_nothing() {
    for is_deep in [false, true] {
        for (pause, expected) in [(0., "inner tap"), (1., "inner hold")] {
            let held = |waits: bool, frees: bool| {
                played(is_deep, &[
                    &|page| hold(page, 100., 45.),
                    &|page| wait_for(page, waits),
                    &|page| page.wait(pause),
                    &|_| (),
                    &|page| if frees { wait_for(page, false) },
                    &|page| let_go(page, 100., 45.),
                ])
            };
            assert_eq!(held(false, false), [expected], "{is_deep}");
            assert_eq!(held(true, false), [""; 0], "{is_deep} {expected}");
            if pause == 0. {
                assert_eq!(held(true, true), [""; 0], "{is_deep} freed");
            }
        }
    }
}

#[test]
fn a_slider_held_on_an_inner_page_that_turns_busy_does_not_change() {
    let dragged = |waits: bool| {
        played(false, &[
            &|page| hold(page, 20., 80.),
            &|page| wait_for(page, waits),
            &|_| (),
            &|page| mouse_at(page, 150., 80., true),
            &|page| let_go(page, 150., 80.),
        ])
    };
    let events = |waits: bool| dragged(waits).len();
    assert!(events(true) < events(false), "{:?} {:?}", dragged(true), dragged(false));
}
