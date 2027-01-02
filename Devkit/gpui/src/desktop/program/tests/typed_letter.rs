use super::*;
use std::{cell::RefCell, rc::Rc};

const SEARCH: &str = "state query = \"\"\nTextField(\"Find\", text: $query).id(\"search\").frame(width: 200, height: 100)";
const HOLDS: &str = "state query = \"\"\nVStack { Media(\"inner\").frame(width: 200, height: 100) }";
const OTHERS: &str = r#"
    state query = ""
    state word = ""
    VStack(spacing: 0) {
        TextField("Find", text: $query).id("search").frame(width: 200, height: 20)
        TextField("Word", text: $word).secure().id("word").frame(width: 200, height: 20)
        CodeField(count: 4).secretField("code").id("code").frame(width: 200, height: 40)
        TextField("Off", text: $query).disabled(true).id("off").frame(width: 200, height: 20)
    }
"#;

#[derive(Clone, Copy, Debug)]
enum Place {
    Own,
    Inner,
}

fn state(page: u64, slot: usize) -> String {
    loom_bridge::with_page(page, |page| page.session().values().text(page.session().state()[slot]).unwrap()).unwrap()
}

fn shown(cx: &mut TestAppContext, place: Place, test: impl FnOnce(&mut TestAppContext, AnyWindowHandle, u64, &Rc<RefCell<Vec<String>>>)) {
    let (outer, inner) = match place {
        Place::Own => (page_of(7, SEARCH), None),
        Place::Inner => (page_of(7, HOLDS), Some(page_of(8, SEARCH))),
    };
    open_pages(cx, &[(7, outer)]);
    let window = handle(7).unwrap();
    if let Some(inner) = inner {
        HELD.set(vec![(7, "inner", inner)]);
        stir_host(outer);
        draw(cx, window);
    }
    offers();
    let heard = Rc::new(RefCell::new(Vec::new()));
    test(cx, window, inner.unwrap_or(outer), &heard);
    ON_TEXT.take();
    OFFERS.take();
    COVERED.set(Some(vec![0]));
    HELD.take();
    assert!(loom_bridge::loom_bridge_free(outer));
}

fn on_letter(heard: &Rc<RefCell<Vec<String>>>, run: impl Fn() + 'static) {
    let heard = heard.clone();
    ON_TEXT.set(Some(Box::new(move || {
        heard.borrow_mut().push("letter".into());
        run();
    })));
}

fn focus(id: &'static str) {
    program::led_pages().last().unwrap().focus_field(id, false);
}

fn leave(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, _, _| {
        loom_host_select_window(7);
        program::led_pages().last().unwrap().end_typing();
        loom_host_select_window(0);
    })
    .unwrap();
    draw(cx, window);
}

fn keys(cx: &mut TestAppContext, window: AnyWindowHandle, typed: &[(&str, bool)]) {
    cx.update_window(window, |_, window, _| {
        enter(window);
        for &(text, is_held) in typed {
            field::type_without_field(text, is_held, 0);
        }
    })
    .unwrap();
    cx.run_until_parked();
    draw(cx, window);
}

fn put(page: u64, value: &str) {
    let row = [Input::Int(loom_bridge::commands::SET), Input::Int(0), Input::Text(value)];
    assert!(loom_bridge::command_page(page, &[Input::Text("send"), Input::Double(0.), Input::List(&row), Input::Bool(false)]).is_some());
}

#[test]
fn a_letter_that_opens_a_search_stands_in_it() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            press_key(cx, window, "l->l");
            draw(cx, window);
            assert_eq!(state(page, 0), "l", "{place:?}");
            assert_eq!(heard.borrow().len(), 1, "{place:?}");
        }));
    }
}

#[test]
fn letters_typed_before_the_next_frame_all_arrive_in_order() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            keys(cx, window, &["L", "a", "b", " ", "2"].map(|letter| (letter, false)));
            assert_eq!(state(page, 0), "Lab 2", "{place:?}");
            assert_eq!(heard.borrow().len(), 1, "{place:?}");
        }));
    }
}

#[test]
fn signs_and_digits_of_every_alphabet_reach_the_search_they_open() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            let signs = ["п", "é", "ł", "ش", "𠀋", "@", "#", "?", "$", "«", "»", "٣", "/", "7"];
            for sign in signs {
                put(page, "");
                leave(cx, window);
                keys(cx, window, &[(sign, false)]);
                assert_eq!(state(page, 0), sign, "{place:?}");
            }
            assert_eq!(heard.borrow().len(), signs.len(), "{place:?}");
        }));
    }
}

#[test]
fn a_held_letter_goes_on_in_the_field_it_opened() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            keys(cx, window, &[("l", false)]);
            keys(cx, window, &[("l", true)]);
            assert_eq!(state(page, 0), "ll", "{place:?}");
            assert_eq!(heard.borrow().len(), 1, "{place:?}");
        }));
    }
}

#[test]
fn a_letter_that_a_key_uses_is_not_typed() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            OFFERS.set(Some(vec![1]));
            press_key(cx, window, "l->l");
            draw(cx, window);
            assert_eq!(state(page, 0), "", "{place:?}");
            OFFERS.take();
            press_key(cx, window, "a->a");
            draw(cx, window);
            assert_eq!(state(page, 0), "a", "{place:?}");
            assert_eq!(heard.borrow().len(), 1, "{place:?}");
        }));
    }
}

#[test]
fn a_letter_that_opens_a_field_of_a_view_of_the_host_stays_out_of_the_page() {
    for taken in [1, 0] {
        two(|cx, _, _| shown(cx, Place::Own, |cx, window, page, heard| {
            on_letter(heard, move || {
                field::loom_host_field(5, false, c"".into(), false, 0, 0, u32::MAX, u32::MAX, 0., 0., 1., 16.);
                OFFERS.set(Some(vec![taken]));
            });
            press_key(cx, window, "l->l");
            draw(cx, window);
            assert_eq!(state(page, 0), "");
            assert_eq!(heard.borrow().len(), 1);
        }));
    }
}

fn others(test: impl FnOnce(&mut TestAppContext, AnyWindowHandle, u64, &Rc<RefCell<Vec<String>>>)) {
    two(|cx, _, _| {
        let page = page_of(7, OTHERS);
        open_pages(cx, &[(7, page)]);
        let window = handle(7).unwrap();
        offers();
        let heard = Rc::new(RefCell::new(Vec::new()));
        test(cx, window, page, &heard);
        ON_TEXT.take();
        OFFERS.take();
        COVERED.set(Some(vec![0]));
        assert!(loom_bridge::loom_bridge_free(page));
    });
}

fn lengths(page: u64) -> [usize; 3] {
    [state(page, 0).len(), state(page, 1).len(), loom_bridge::with_page(page, |page| page.secret_text("code").map_or(0, |text| text.len())).unwrap()]
}

#[test]
fn a_letter_of_a_focused_secret_field_never_reaches_the_search() {
    others(|cx, window, page, heard| {
        click_at(cx, window, 30.);
        draw(cx, window);
        on_letter(heard, || focus("search"));
        type_letter(cx, window, "l");
        assert_eq!(lengths(page), [0, 1, 0]);
        assert!(heard.borrow().is_empty());
    });
}

#[test]
fn a_secret_field_or_a_code_field_the_app_opens_gets_the_letter_once() {
    for place in [Place::Own, Place::Inner] {
        for (id, typed) in [("word", [0, 1, 0]), ("code", [0, 0, 1])] {
            two(|cx, _, _| {
                let (outer, inner) = match place {
                    Place::Own => (page_of(7, OTHERS), None),
                    Place::Inner => (page_of(7, HOLDS), Some(page_of(8, OTHERS))),
                };
                open_pages(cx, &[(7, outer)]);
                let window = handle(7).unwrap();
                if let Some(inner) = inner {
                    HELD.set(vec![(7, "inner", inner)]);
                    stir_host(outer);
                    draw(cx, window);
                }
                offers();
                let heard = Rc::new(RefCell::new(Vec::new()));
                on_letter(&heard, move || focus(id));
                keys(cx, window, &[("7", false)]);
                assert_eq!(lengths(inner.unwrap_or(outer)), typed, "{place:?} {id}");
                if inner.is_some() {
                    assert_eq!(state(outer, 0).len(), 0, "{place:?} {id}");
                }
                assert_eq!(heard.borrow().len(), 1, "{place:?} {id}");
                ON_TEXT.take();
                HELD.take();
                assert!(loom_bridge::loom_bridge_free(outer));
            });
        }
    }
}

const KEYED: &str = r#"
    state query = ""
    state word = ""
    state again = ""
    VStack(spacing: 0) {
        TextField("Find", text: $query).id("search").frame(width: 200, height: 20)
        TextField("Word", text: $word).secure().id("word").frame(width: 200, height: 20)
        TextField("Again", text: $again).secure().id("again").frame(width: 200, height: 20)
    }
"#;

const AROUND: &str = "VStack(spacing: 0) { Media(\"inner\").frame(width: 200, height: 60) }";

#[test]
fn a_backspace_after_a_left_field_reaches_that_field_when_the_app_gives_it_back_and_no_other() {
    for place in [Place::Own, Place::Inner] {
        for (left, slot) in [("word", 1), ("search", 0)] {
            for given in ["word", "search", "again"] {
                two(|cx, _, _| {
                    let (outer, inner) = match place {
                        Place::Own => (page_of(7, KEYED), None),
                        Place::Inner => (page_of(7, AROUND), Some(page_of(8, KEYED))),
                    };
                    open_pages(cx, &[(7, outer)]);
                    let window = handle(7).unwrap();
                    if let Some(inner) = inner {
                        HELD.set(vec![(7, "inner", inner)]);
                        stir_host(outer);
                        draw(cx, window);
                    }
                    let page = inner.unwrap_or(outer);
                    offers();
                    cx.update_window(window, |_, _, _| {
                        loom_host_select_window(7);
                        focus(left);
                        loom_host_select_window(0);
                    })
                    .unwrap();
                    draw(cx, window);
                    type_letter(cx, window, "a");
                    type_letter(cx, window, "b");
                    leave(cx, window);
                    let read = || [state(page, 0), state(page, 1), state(page, 2)];
                    let mut expected = read();
                    assert_eq!(expected[slot], "ab", "{place:?} {left}");
                    ON_KEY.set(Some(Box::new(move || focus(given))));
                    press_key(cx, window, "backspace");
                    draw(cx, window);
                    ON_KEY.take();
                    if given == left {
                        expected[slot] = "a".into();
                    }
                    assert_eq!(read(), expected, "{place:?} {left} given {given}");
                    HELD.take();
                    assert!(loom_bridge::loom_bridge_free(outer));
                });
            }
        }
    }
}

#[test]
fn a_letter_is_not_handed_to_a_field_under_a_modal_page() {
    others(|cx, window, page, heard| {
        on_letter(heard, || {
            focus("search");
            COVERED.set(Some(vec![1]));
        });
        press_key(cx, window, "l->l");
        draw(cx, window);
        assert_eq!(state(page, 0), "");
        assert_eq!(heard.borrow().len(), 1);
    });
}

#[test]
fn a_letter_goes_nowhere_when_the_field_declines_the_focus() {
    others(|cx, window, page, heard| {
        on_letter(heard, || focus("off"));
        press_key(cx, window, "l->l");
        draw(cx, window);
        assert_eq!(lengths(page), [0, 0, 0]);
        assert_eq!(heard.borrow().len(), 1);
    });
}

#[test]
fn a_whole_word_returns_the_keyboard_to_the_field_of_the_page() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            on_letter(heard, || focus("search"));
            for text in ["so", "@ada", ":)", "'q", "e\u{301}e"] {
                put(page, "");
                leave(cx, window);
                keys(cx, window, &[(text, false)]);
                assert_eq!(state(page, 0), text, "{place:?}");
            }
        }));
    }
}

#[test]
fn a_composed_first_letter_stands_in_the_field_the_app_focuses() {
    for place in [Place::Own, Place::Inner] {
        two(|cx, _, _| shown(cx, place, |cx, window, page, heard| {
            cx.update_window(window, |_, _, _| {
                loom_host_select_window(7);
                field::loom_host_field(5, true, c"".into(), false, 0, 0, u32::MAX, u32::MAX, 0., 0., 0., 0.);
                loom_host_select_window(0);
            })
            .unwrap();
            on_letter(heard, || focus("search"));
            let compose = |cx: &mut TestAppContext, kind, text: &str| {
                cx.update_window(window, |_, window, cx| {
                    enter(window);
                    field::replay(kind, text, Some(text.encode_utf16().count()..text.encode_utf16().count()), window, cx);
                })
                .unwrap();
                draw(cx, window);
            };
            for part in ["にほ", "にほん"] {
                compose(cx, 1, part);
                assert_eq!(state(page, 0), part, "{place:?}");
            }
            compose(cx, 0, "日本");
            assert_eq!(state(page, 0), "日本", "{place:?}");
            assert_eq!(heard.borrow().len(), 1, "{place:?}");
        }));
    }
}

#[test]
fn a_composed_letter_is_not_handed_to_a_secret_field() {
    others(|cx, window, page, heard| {
        cx.update_window(window, |_, _, _| {
            loom_host_select_window(7);
            field::loom_host_field(5, true, c"".into(), false, 0, 0, u32::MAX, u32::MAX, 0., 0., 0., 0.);
            loom_host_select_window(0);
        })
        .unwrap();
        on_letter(heard, || focus("word"));
        cx.update_window(window, |_, window, cx| {
            enter(window);
            field::replay(1, "にほ", Some(2..2), window, cx);
        })
        .unwrap();
        draw(cx, window);
        assert_eq!(lengths(page), [0, 0, 0]);
        assert_eq!(heard.borrow().len(), 1);
    });
}

#[test]
fn a_page_in_front_keeps_letters_from_the_field_behind_it() {
    two(|cx, _, _| shown(cx, Place::Inner, |cx, window, page, heard| {
        on_letter(heard, || focus("search"));
        COVERED.set(Some(vec![1]));
        keys(cx, window, &[("s", false), ("o", false)]);
        assert_eq!(state(page, 0), "");
    }));
}

#[test]
fn a_modal_page_the_app_opens_keeps_the_letter_from_the_search_behind_it() {
    two(|cx, _, _| {
        let [outer, behind, front] = [page_of(7, "VStack { Media(\"behind\").frame(width: 200, height: 50)\nMedia(\"front\").frame(width: 200, height: 50) }"), page_of(8, SEARCH), page_of(9, SEARCH)];
        open_pages(cx, &[(7, outer)]);
        let window = handle(7).unwrap();
        HELD.set(vec![(7, "behind", behind), (7, "front", front)]);
        stir_host(outer);
        draw(cx, window);
        offers();
        let heard = Rc::new(RefCell::new(Vec::new()));
        on_letter(&heard, move || {
            program::led_pages()[1].focus_field("search", false);
            COVERED.set(Some([&[0][..], &front.to_le_bytes(), &front.to_le_bytes()].concat()));
        });
        keys(cx, window, &[("s", false)]);
        assert_eq!(state(behind, 0), "");
        assert_eq!(state(front, 0), "");
        ON_TEXT.take();
        COVERED.set(Some(vec![0]));
        HELD.take();
        assert!(loom_bridge::loom_bridge_free(outer));
    });
}

#[test]
fn a_letter_is_not_handed_to_a_search_under_a_busy_view() {
    two(|cx, _, _| {
        let document = "VStack { Media(\"free\").frame(width: 200, height: 40)\nVStack { Media(\"held\").frame(width: 200, height: 40) }.busy(true) }";
        let [outer, free, held] = [page_of(7, document), page_of(8, SEARCH), page_of(9, SEARCH)];
        open_pages(cx, &[(7, outer)]);
        let window = handle(7).unwrap();
        HELD.set(vec![(7, "free", free), (7, "held", held)]);
        stir_host(outer);
        draw(cx, window);
        offers();
        let heard = Rc::new(RefCell::new(Vec::new()));
        on_letter(&heard, || program::led_pages()[2].focus_field("search", false));
        keys(cx, window, &[("s", false)]);
        assert_eq!([state(free, 0), state(held, 0)], ["", ""]);
        assert_eq!(heard.borrow().len(), 1);
        ON_TEXT.take();
        HELD.take();
        assert!(loom_bridge::loom_bridge_free(outer));
    });
}
