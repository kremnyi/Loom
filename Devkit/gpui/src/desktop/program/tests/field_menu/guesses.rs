use super::*;
use loom_bridge::{Surroundings, SystemChecker};
use std::{sync::{Arc, Mutex}, thread, time::Duration};

#[derive(Default)]
struct Words {
    heard: Mutex<Vec<String>>,
    learned: Mutex<Vec<String>>,
}

impl Words {
    fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }
}

impl SystemChecker for Words {
    fn preferred(&self) -> Vec<String> { vec!["en-US".into()] }
    fn supported(&self) -> Vec<String> { vec!["en-US".into()] }
    fn mistakes(&self, _: &[String], words: &[String]) -> Option<Vec<bool>> {
        self.heard.lock().unwrap().extend_from_slice(words);
        let learned = self.learned.lock().unwrap();
        Some(words.iter().map(|word| ["wrold", "teh", "wazd", "qqqqqqqq"].contains(&word.as_str()) && !learned.contains(word)).collect())
    }
    fn suggestions(&self, _: &str, word: &str, limit: usize) -> Vec<String> {
        self.heard.lock().unwrap().push(word.to_owned());
        let found: Vec<String> = match word {
            "wrold" => vec!["world".into(), "worlds".into()],
            "teh" => vec!["the".into()],
            "wazd" => (b'a'..b'u').map(|letter| format!("wa{}d", letter as char)).collect(),
            _ => Vec::new(),
        };
        found.into_iter().take(limit).collect()
    }
    fn learn(&self, _: &str, word: &str) -> bool {
        self.learned.lock().unwrap().push(word.to_owned());
        true
    }
}

fn speller(words: &Arc<Words>) -> u64 {
    let nowhere = std::env::temp_dir().join("loom-menu-without-dictionaries");
    let folders = ["DICPATH", "XDG_DATA_HOME", "XDG_DATA_DIRS", "LOCALAPPDATA"].map(|name| (name, nowhere.clone().into_os_string()));
    let surroundings = Surroundings::new(folders.into_iter().chain([("LANG", "en_US.UTF-8".into())]), nowhere);
    loom_bridge::open_speller_in(surroundings, Some(words.clone()))
}

type Step<'a> = Box<dyn FnMut(&Page) -> bool + 'a>;

fn once<'a>(mut work: impl FnMut(&Page) + 'a) -> Step<'a> {
    Box::new(move |page| {
        work(page);
        true
    })
}

fn until<'a>(work: impl FnMut(&Page) -> bool + 'a) -> Step<'a> {
    Box::new(work)
}

fn ready<'a>() -> Step<'a> {
    until(|page| menu(page).is_some_and(|(_, is_ready)| is_ready))
}

fn frames<'a>(count: u32) -> Step<'a> {
    let mut left = count;
    until(move |_| {
        left -= 1;
        left == 0
    })
}

fn run(source: &str, size: [f32; 2], words: &Arc<Words>, mut steps: Vec<Step<'_>>) {
    let (mut at, mut waited) = (0, 0);
    film(source, size, |index, page| {
        if index == 0 {
            crate::desktop::program::system::give_speller(speller(words));
            return true;
        }
        let Some(step) = steps.get_mut(at) else { return false };
        if step(page) {
            at += 1;
        } else {
            waited += 1;
            assert!(waited < 2000, "step {at} never happened: {:?}", menu(page));
            thread::sleep(Duration::from_millis(1));
        }
        true
    });
    crate::desktop::program::system::forget();
    assert_eq!(at, steps.len());
}

fn menu(page: &Page) -> Option<(Vec<String>, bool)> {
    page.with(|page| page.edit_menus().open().map(|menu| (menu.rows.iter().map(|row| row.title.clone()).collect(), menu.is_ready()))).unwrap()
}

fn titles(page: &Page) -> Vec<String> {
    menu(page).map(|menu| menu.0).unwrap_or_default()
}

fn text(page: &Page) -> String {
    page.with(|page| page.field_edit().map(|edit| edit.text().to_owned())).unwrap().unwrap_or_default()
}

fn marks(page: &Page) -> Vec<std::ops::Range<usize>> {
    loom_bridge::with_page_snapshot(page.0.id, |snapshot| {
        let (element, _) = snapshot.layout.focused_field()?;
        Some(snapshot.layout.misspelled(element)?.marks.clone())
    }).flatten().unwrap_or_default()
}

fn spot(offset: usize) -> [f32; 2] {
    let caret = crate::desktop::program::rect(field::published().unwrap().0, offset as u32, offset as u32);
    [caret.x as f32 + 1., (caret.y + caret.h / 2.) as f32]
}

fn right_at(page: &Page, offset: usize) {
    let [x, y] = spot(offset);
    page.press_menu([x.into(), y.into()], 0);
}

const SIZE: [f32; 2] = [300., 480.];
const EDITING: [&str; 7] = ["Undo", "Redo", "Cut", "Copy", "Paste", "Delete", "Select All"];
const TWO: &str = r#"
    state text = "hello wrold "
    VStack(spacing: 0) {
        TextField("Message", text: $text).id("name").lineLimit(5).frame(width: 300, height: 90)
        TextField("Other").id("other").frame(width: 300, height: 30)
    }.frame(width: 300, height: 480, alignment: .top)
"#;

fn offered_for_wrold() -> Vec<String> {
    ["world", "worlds", "Ignore Spelling", "Learn Spelling"].iter().chain(&EDITING).map(|&title| title.to_owned()).collect()
}

#[test]
fn the_menu_of_a_misspelled_word_opens_whole_when_the_guesses_are_found() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| {
            right_at(page, 8);
            let (rows, is_ready) = menu(page).unwrap();
            assert!(!is_ready && rows.contains(&"Ignore Spelling".to_owned()), "{rows:?}");
            for key in ["x", "down", "enter", "space"] {
                page.key(key, 0);
            }
            assert_eq!(menu(page).map(|menu| menu.1), Some(false));
        }),
        once(|page| {
            assert_eq!(text(page), "hello wrold ");
            assert!(menu(page).is_some());
        }),
        ready(),
        once(|page| {
            assert_eq!(text(page), "hello wrold ");
            assert_eq!(titles(page), offered_for_wrold());
            assert_eq!(page.with(|page| page.edit_menus().open().unwrap().selected), Some(None));
            pick(page, "world");
        }),
        once(|page| assert_eq!(text(page), "hello world ")),
    ]);
}

#[test]
fn late_guesses_do_not_open_a_closed_menu_on_a_word() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| {
            right_at(page, 8);
            assert_eq!(menu(page).map(|menu| menu.1), Some(false));
            press(page, "escape");
        }),
        frames(40),
        once(|page| {
            assert_eq!(menu(page), None);
            right_at(page, 8);
        }),
        ready(),
        once(|page| {
            press(page, "escape");
            right_at(page, 8);
            click(page, 20., 105.);
        }),
        frames(40),
        once(|page| assert_eq!(menu(page), None)),
    ]);
}

#[test]
fn a_closed_menu_on_a_word_stops_its_search() {
    let words: Arc<Words> = Arc::default();
    let heard = Cell::new(0);
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| {
            right_at(page, 8);
            press(page, "escape");
        }),
        frames(20),
        once(|_| heard.set(words.heard().len())),
        frames(20),
        once(|page| {
            assert_eq!(words.heard().len(), heard.get());
            right_at(page, 8);
        }),
        ready(),
        once(|page| assert_eq!(titles(page)[..2], ["world", "worlds"])),
    ]);
}

#[test]
fn a_guess_is_applied_only_while_the_word_stands_in_its_place() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| right_at(page, 8)),
        ready(),
        once(|page| _ = page.set("text", Input::Text("hello wrolx "))),
        once(|page| {
            assert_eq!(text(page), "hello wrolx ");
            if menu(page).is_some() {
                pick(page, "world");
            }
        }),
        once(|page| assert_eq!(text(page), "hello wrolx ")),
    ]);
}

#[test]
fn a_guess_replaces_the_word_in_one_step() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| right_at(page, 8)),
        ready(),
        once(|page| pick(page, "world")),
        once(|page| {
            assert_eq!(text(page), "hello world ");
            assert_eq!(marks(page), Vec::<std::ops::Range<usize>>::new());
            right_at(page, 2);
        }),
        once(|page| pick(page, "Undo")),
        frames(3),
        once(|page| {
            assert_eq!(text(page), "hello wrold ");
            assert_eq!(marks(page), [6..11]);
        }),
    ]);
}

#[test]
fn ignore_and_learn_take_the_mark_away() {
    for (command, is_learned) in [("Ignore Spelling", false), ("Learn Spelling", true)] {
        let words: Arc<Words> = Arc::default();
        run(TWO, SIZE, &words, vec![
            once(|page| _ = press(page, "tab")),
            once(|page| right_at(page, 8)),
            ready(),
            once(|page| {
                assert_eq!(marks(page), [6..11]);
                pick(page, command);
            }),
            frames(20),
            once(|page| {
                assert_eq!(text(page), "hello wrold ");
                assert_eq!(marks(page), Vec::<std::ops::Range<usize>>::new(), "{command}");
                right_at(page, 8);
                assert_eq!(titles(page), EDITING, "{command}");
            }),
        ]);
        assert_eq!(!words.learned.lock().unwrap().is_empty(), is_learned, "{command}");
    }
}

#[test]
fn the_menu_of_a_selected_word_offers_corrections() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| {
            let [x, y] = spot(8);
            click(page, x, y);
            let (button, position, modifiers) = (MouseButton::Left, at(x, y), Modifiers::default());
            page.input(PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count: 2, first_mouse: false }));
            page.input(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count: 2 }));
        }),
        once(|page| {
            assert_eq!(page.with(|page| page.field_edit().map(|edit| edit.selection())).flatten(), Some(6..11));
            right_at(page, 8);
        }),
        ready(),
        once(|page| {
            assert_eq!(titles(page), offered_for_wrold());
            press(page, "escape");
        }),
        frames(2),
        once(|page| _ = press(page, "menu")),
        ready(),
        once(|page| assert_eq!(titles(page), offered_for_wrold(), "from the keyboard")),
    ]);
}

#[test]
fn a_right_word_beside_a_wrong_one_has_the_plain_menu() {
    let words = Arc::default();
    run(TWO, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| {
            right_at(page, 2);
            assert_eq!(titles(page), EDITING);
            assert_eq!(menu_widths(page).0, 160.);
        }),
    ]);
}

#[test]
fn no_guesses_cannot_be_chosen() {
    let words = Arc::default();
    run(&TWO.replace("hello wrold ", "qqqqqqqq hello "), SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| right_at(page, 3)),
        ready(),
        once(|page| {
            let first = page.with(|page| page.edit_menus().open().map(|menu| (menu.rows[0].title.clone(), menu.rows[0].enabled))).unwrap();
            assert_eq!(first, Some(("No Guesses Found".to_owned(), false)));
            pick(page, "No Guesses Found");
        }),
        once(|page| assert_eq!(text(page), "qqqqqqqq hello ")),
    ]);
}

#[test]
fn the_menu_of_a_wrong_word_keeps_its_last_row_inside_a_small_window() {
    let words = Arc::default();
    let source = r#"state text = "wazd "
        TextField("Message", text: $text).lineLimit(5).frame(width: 300, height: 90)"#;
    run(source, [300., 360.], &words, vec![
        once(|page| _ = press(page, "tab")),
        once(|page| right_at(page, 1)),
        ready(),
        once(|page| {
            let (title, bottom, count) = page.with(|page| {
                let rows = &page.edit_menus().open().unwrap().rows;
                let last = rows.last().unwrap();
                (last.title.clone(), last.frame.y + last.frame.height, rows.len())
            }).unwrap();
            assert_eq!(title, "Select All");
            assert!(bottom <= 360., "{bottom}");
            assert!(count > EDITING.len() + 2, "{count}");
        }),
    ]);
}

#[test]
fn the_menu_of_a_wrong_word_is_in_the_language_of_the_app() {
    let words: Arc<Words> = Arc::default();
    let mut shown = (0., Vec::new(), Vec::new());
    translated(&RUSSIAN, "state text = \"wrold \"\nTextField(\"Name\", text: $text).lineLimit(5).fillWidth().fillHeight()", |index, page| {
        match index {
            0 => crate::desktop::program::system::give_speller(speller(&words)),
            1 => _ = press(page, "tab"),
            2 => right_at(page, 2),
            _ if !menu(page).is_some_and(|menu| menu.1) => {
                assert!(index < 2000);
                thread::sleep(Duration::from_millis(1));
            }
            _ => {
                shown = (menu_widths(page).0, titles(page), read_aloud(page).into_iter().map(|row| row.texts[0].clone()).collect::<Vec<_>>());
                return false;
            }
        }
        true
    });
    crate::desktop::program::system::forget();
    let expected: Vec<String> = ["world", "worlds", "Ignore Spelling", "Learn Spelling"].into_iter().chain(RUSSIAN[..7].iter().map(|word| word.1)).map(str::to_owned).collect();
    assert_eq!((shown.1, shown.2), (expected.clone(), expected));
    assert!(shown.0 >= 160., "{}", shown.0);
}

#[test]
fn a_secret_field_never_gives_its_text_to_the_dictionary_and_never_offers_to_learn_it() {
    for modifiers in [".secure()", ".secretField(\"pin\")", ".lineLimit(5).secure()", ".lineLimit(5).secretField(\"pin\")"] {
        let words: Arc<Words> = Arc::default();
        let source = format!("VStack(spacing: 0) {{ TextField(\"Hidden\"){modifiers}.frame(width: 300, height: 90) }}.frame(width: 300, height: 480, alignment: .top)");
        run(&source, SIZE, &words, vec![
            once(|page| _ = press(page, "tab")),
            once(|page| page.commit("wrold teh ")),
            frames(3),
            once(|page| assert_eq!(text(page).chars().count(), 10, "{modifiers}")),
            once(|page| _ = right_at(page, 2)),
            frames(20),
            once(|page| {
                let rows = titles(page);
                assert!(rows.contains(&"Paste".to_owned()), "{modifiers} {rows:?}");
                assert_eq!(rows, EDITING, "{modifiers}");
                press(page, "escape");
            }),
            once(|page| _ = press(page, "menu")),
            frames(20),
            once(|page| assert_eq!(titles(page), EDITING, "{modifiers}")),
        ]);
        assert_eq!(words.heard(), Vec::<String>::new(), "{modifiers}");
        assert!(words.learned.lock().unwrap().is_empty());
    }
}

#[test]
fn the_menu_of_a_secret_field_does_not_offer_the_word_of_the_field_left_before_it() {
    let words = Arc::default();
    let source = r#"
        state text = "wrold "
        VStack(spacing: 0) {
            TextField("Message", text: $text).lineLimit(5).frame(width: 300, height: 90)
            TextField("Hidden").lineLimit(5).secretField("pin").frame(width: 300, height: 90)
        }.frame(width: 300, height: 480, alignment: .top)
    "#;
    run(source, SIZE, &words, vec![
        once(|page| _ = press(page, "tab")),
        frames(3),
        once(|page| _ = press(page, "tab")),
        frames(3),
        once(|page| page.commit("wrold ")),
        frames(3),
        once(|page| _ = right_at(page, 2)),
        frames(20),
        once(|page| assert_eq!(titles(page), EDITING)),
    ]);
}

#[test]
fn a_guess_of_a_field_of_an_inner_page_replaces_the_word_there() {
    const HOLDS: &str = r#"VStack(spacing: 0) { Rect().fill(.white).frame(width: 300, height: 100); Media("one").frame(width: 300, height: 60) }.frame(width: 300, height: 480, alignment: .top)"#;
    const INNER: &str = r#"
        state text = "wrold "
        TextField("In", text: $text).lineLimit(3).frame(width: 280, height: 60).onChange { emit("typed", newValue) }
    "#;
    let words = Arc::default();
    let heard = Heard::default();
    let inside = RefCell::new(None);
    run(HOLDS, SIZE, &words, vec![
        once(|page| *inside.borrow_mut() = Some(put_inside(page, "one", INNER, &heard, "one"))),
        frames(3),
        once(|page| right_click(page, 20., 290.)),
        ready(),
        once(|page| {
            assert_eq!(titles(page), offered_for_wrold());
            pick(page, "world");
        }),
        frames(3),
        once(|_| assert_eq!(text(inside.borrow().as_ref().unwrap()), "world ")),
    ]);
    assert_eq!(heard.take(), [r#"one typed Text("world ")"#]);
}
