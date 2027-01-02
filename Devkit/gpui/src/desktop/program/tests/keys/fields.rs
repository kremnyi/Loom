use super::*;

const PEOPLE: &str = r#"[["id": 1, "title": "P1"], ["id": 2, "title": "P2"], ["id": 3, "title": "P3"]]"#;

fn field_of(people: &str, query: &str) -> String {
    format!(r#"
        state people = {people}
        state query = "{query}"
        TokenField("Find", text: $query, tokens: people).frame(width: 200).id("t")
            .onRemove {{ emit("remove", id); people = filter(people, p => p.id != id) }}
            .onChange {{ emit("typed", newValue) }}
    "#)
}

fn chosen(page: &Page) -> Vec<String> {
    let rows = read_aloud(page).into_iter().filter(|row| row.flags & screen_access::SELECTED != 0);
    rows.map(|Row { texts: [label, ..], .. }| label).collect()
}

fn click_token(page: &Page, name: &str) {
    let rows = read_aloud(page);
    let [x, y, _, height] = row(&rows, name).frame;
    click(page, x + 4., y + height / 2.);
}

#[test]
fn commands_of_an_empty_token_field_let_go_of_the_chosen_person() {
    let commands: [fn(&Page); 5] = [
        |page| press(page, "ctrl-a"),
        |page| press(page, "ctrl-end"),
        |page| press(page, "home"),
        |page| act(page, row(&read_aloud(page), "Find"), EDITS, f64::NAN, ""),
        |page| act(page, row(&read_aloud(page), "Find"), FOCUSES, f64::NAN, ""),
    ];
    for (at, command) in commands.into_iter().enumerate() {
        let seen = Heard::default();
        let (before, after) = (seen.clone(), seen.clone());
        let heard = run_sized(&field_of(PEOPLE, ""), 60., &[
            &|page, _| click_token(page, "P2"),
            &move |page, _| before.borrow_mut().extend(chosen(page)),
            &|page, _| command(page),
            &move |page, _| {
                after.borrow_mut().push("after".into());
                after.borrow_mut().extend(chosen(page));
            },
        ]);
        assert_eq!((heard, seen.take()), (vec![], vec!["P2".to_owned(), "after".into()]), "{at}");
    }
}

#[test]
fn a_paste_of_only_line_breaks_keeps_the_chosen_person() {
    let seen = Heard::default();
    let told = seen.clone();
    let look = move |page: &Page| told.borrow_mut().push(chosen(page).join("+"));
    let heard = run_sized(&field_of(PEOPLE, ""), 60., &[
        &|page, _| click_token(page, "P2"),
        &|_, _| field::paste_keyboard("\n", false),
        &|page, _| look(page),
        &|_, _| field::paste_keyboard("\r\n", false),
        &|page, _| look(page),
        &|_, _| field::paste_keyboard("a\r\nb", false),
        &|page, _| look(page),
    ]);
    assert_eq!((heard, seen.take()), (vec!["typed a b".to_owned()], vec!["P2".to_owned(), "P2".into(), "".into()]));
}

#[test]
fn a_token_field_that_passes_its_focus_on_leaves_the_caret_of_the_other_field() {
    let source = r#"
        state query = ""
        state other = "abc"
        VStack(spacing: 0) {
            TokenField("Find", text: $query, tokens: [["id": 1, "title": "P1"]]).frame(width: 200).id("t").onFocus { if focused { ui.focus("other") } }
            TextField("Other", text: $other).id("other").frame(width: 200, height: 30).onChange { emit("other", newValue) }
        }
    "#;
    let heard = run_sized(source, 90., &[&|page, _| click_token(page, "P1"), &|page, _| press(page, "d")]);
    assert_eq!(heard, ["other abcd"]);
}

#[test]
fn a_screen_reader_finds_the_text_of_a_token_field_in_its_row() {
    let people = |count: usize| {
        let all: Vec<_> = (1..=count).map(|id| format!(r#"["id": {id}, "title": ""]"#)).collect();
        format!("[{}]", all.join(", "))
    };
    for action in [REVEALS, FOCUSES] {
        let seen = Heard::default();
        let told = seen.clone();
        let look = move |page: &Page| {
            let rows = read_aloud(page);
            let [_, y, width, height] = row(&rows, "Find").frame;
            told.borrow_mut().push(format!("{} {}", width > 0. && height > 0., y + height));
        };
        run_sized(&field_of(&people(40), ""), 108., &[
            &|page, _| {
                let delta = gpui::ScrollDelta::Lines(gpui::point(0., 300.));
                page.input(PlatformInput::Scroll(gpui::ScrollEvent { position: at(100., 50.), delta, ..Default::default() }));
            },
            &|page, _| look(page),
            &|page, _| act(page, row(&read_aloud(page), "Find"), action, f64::NAN, ""),
            &|page, _| look(page),
        ]);
        let shown = seen.take();
        assert!(shown[0].starts_with("false"), "{shown:?}");
        assert_eq!(shown[1], "true 104", "{action}");
    }
}

#[test]
fn a_screen_reader_does_not_scroll_to_a_removed_person() {
    let people: Vec<_> = (1..=40).map(|id| format!(r#"["id": {id}, "title": "N{id}"]"#)).collect();
    let seen = Heard::default();
    let told = seen.clone();
    let removed = Rc::new(RefCell::new(None));
    let held = removed.clone();
    let look = move |page: &Page| told.borrow_mut().push(format!("{:?}", row(&read_aloud(page), "N1").frame));
    let heard = run_sized(&field_of(&format!("[{}]", people.join(", ")), ""), 108., &[
        &|page, _| {
            let rows = read_aloud(page);
            let token = row(&rows, "N2");
            let [x, y, width, height] = token.frame;
            *held.borrow_mut() = Some((token.id, token.part));
            click(page, x + width - 14.5, y + height / 2.);
        },
        &|page, _| {
            let delta = gpui::ScrollDelta::Lines(gpui::point(0., -300.));
            page.input(PlatformInput::Scroll(gpui::ScrollEvent { position: at(100., 50.), delta, ..Default::default() }));
        },
        &|page, _| look(page),
        &|page, _| {
            let (id, part) = removed.borrow().unwrap();
            page.perform(id, part, REVEALS, f64::NAN, "");
        },
        &|page, _| look(page),
    ]);
    let shown = seen.take();
    assert_eq!(heard, ["remove Int(2)"]);
    assert_eq!(shown[0], shown[1]);
}

#[test]
fn the_text_moves_back_when_a_removed_person_makes_room() {
    let query = "m".repeat(9);
    let two = r#"[["id": 1, "title": "P1"], ["id": 2, "title": "P2"]]"#;
    for (removes, starts_there) in [(false, false), (true, true)] {
        let heard = run_sized(&field_of(two, &query), 90., &[
            &|page, _| page.focus_field("t", false),
            &|page, _| press(page, "end"),
            &|page, _| {
                if removes {
                    let rows = read_aloud(page);
                    let [x, y, width, height] = row(&rows, "P1").frame;
                    click(page, x + width - 14.5, y + height / 2.);
                }
            },
            &|page, _| {
                let rows = read_aloud(page);
                let [x, y, _, height] = row(&rows, "Find").frame;
                click(page, x + 1., y + height / 2.);
            },
            &|page, _| press(page, "x"),
        ]);
        let typed = heard.last().unwrap();
        assert_eq!(typed == &format!("typed x{query}"), starts_there, "{heard:?}");
    }
}

#[test]
fn a_press_around_an_inner_page_ends_its_typing() {
    let source = r#"VStack(spacing: 0) { Media("one").padding(20).frame(width: 200, height: 100) }"#;
    let inner = r#"
        state name = ""
        VStack { TextField("Name", text: $name).id("name").onChange { emit("typed", newValue) } }
    "#;
    let heard = run_sized(source, 100., &[
        &|page, heard| embed(page, "one", inner, heard, ""),
        &|page, _| click(page, 100., 50.),
        &|page, _| press(page, "a"),
        &|page, _| click(page, 5., 5.),
        &|page, _| press(page, "b"),
    ]);
    assert_eq!(heard, ["typed a"]);
}

fn tokens_over(query: &str) -> String {
    format!(r#"
        state people = [["id": 1, "title": "P1"], ["id": 2, "title": "P2"], ["id": 3, "title": "P3"]]
        state query = "{query}"
        on read() {{ emit("query", query) }}
        VStack(spacing: 0, alignment: .leading) {{
            TokenField("Find", text: $query, tokens: people).id("t")
                .onRemove {{ emit("remove", id == nil ? "nil" : id); people = filter(people, p => p.id != id) }}
                .onChange {{ emit("change", newValue) }}
            Spacer()
        }}
    "#)
}

fn people_told(page: &Page) -> Vec<String> {
    read_aloud(page).into_iter().map(|Row { texts: [label, ..], .. }| label).filter(|label| label != "Find" && label != "Other").collect()
}

fn noted(seen: &Heard, heard: &Heard, page: &Page) {
    seen.borrow_mut().push(format!("chosen {} of {}, heard {}", chosen(page).join("+"), people_told(page).len(), heard.borrow().join("|")));
}

#[test]
fn backspace_chooses_the_last_token_before_it_removes_it() {
    let seen = Heard::default();
    let told = seen.clone();
    let look = move |page: &Page, heard: &Heard| noted(&told, heard, page);
    let heard = run_directed(&tokens_over(""), [300., 200.], false, &[
        &|page, _| page.focus_field("t", false),
        &|page, _| press(page, "a"),
        &|page, _| press(page, "backspace"),
        &look,
        &|page, _| press(page, "backspace"),
        &look,
        &|page, _| press(page, "b"),
        &look,
        &|page, _| press(page, "backspace"),
        &|page, _| press(page, "backspace"),
        &|page, _| press(page, "backspace"),
    ]);
    assert_eq!(heard, ["change a", "change ", "change b", "change ", "remove Int(3)"]);
    assert_eq!(seen.take(), [
        "chosen  of 3, heard change a|change ",
        "chosen P3 of 3, heard change a|change ",
        "chosen  of 3, heard change a|change |change b",
    ]);
}

#[test]
fn selected_text_of_a_token_field_is_deleted_before_a_token() {
    let seen = Heard::default();
    let told = seen.clone();
    let look = move |page: &Page, heard: &Heard| noted(&told, heard, page);
    run_directed(&tokens_over("abc"), [300., 200.], false, &[
        &|page, _| page.focus_field("t", false),
        &|page, _| press(page, "home"),
        &|page, _| press(page, "left"),
        &look,
        &|page, _| press(page, "ctrl-a"),
        &look,
        &|page, _| press(page, "backspace"),
        &look,
    ]);
    assert_eq!(seen.take(), ["chosen P3 of 3, heard ", "chosen  of 3, heard ", "chosen  of 3, heard change "]);
}

#[test]
fn arrows_of_a_token_field_follow_a_query_that_runs_opposite_to_the_window() {
    for (is_mirrored, text, arrow, edited) in [(true, "ab", "right", "a-b"), (false, "אב", "left", "א-ב")] {
        let seen = Heard::default();
        let told = seen.clone();
        let look = move |page: &Page, heard: &Heard| noted(&told, heard, page);
        let heard = run_directed(&tokens_over(text), [300., 200.], is_mirrored, &[
            &|page, _| page.focus_field("t", false),
            &|page, _| press(page, "home"),
            &move |page, _| press(page, arrow),
            &look,
            &|page, _| press(page, "-"),
            &|page, _| assert!(page.handle("read", &[])),
            &|page, _| press(page, "home"),
            &move |page, _| press(page, arrow),
            &|page, _| press(page, "backspace"),
            &look,
            &|page, _| press(page, "home"),
            &|page, _| press(page, "backspace"),
            &move |page, _| press(page, arrow),
            &look,
        ]);
        let shown = seen.take();
        let rest: String = text.chars().skip(1).collect();
        assert_eq!(shown[0], "chosen  of 3, heard ", "{text}");
        assert!(heard.contains(&format!("query {edited}")), "{heard:?}");
        assert!(shown[1].starts_with("chosen  of 3, ") && shown[1].ends_with(&format!("|change -{rest}")), "{shown:?}");
        assert!(shown[2].starts_with("chosen P2 of 3, "), "{shown:?}");
    }
}

#[test]
fn a_query_that_the_document_rewrites_while_it_is_typed_stays_as_rewritten() {
    for (first, names) in [("ann,bo", &["ann", "eve"][..]), ("a", &["A"]), ("ann,", &["ann"])] {
        let source = r#"
            state people = []
            state query = ""
            on read() { emit("query", query) }
            VStack {
                TokenField("Find", text: $query, tokens: people).id("t").onChange {
                    if newValue == "ann,bo" {
                        people = people + [["id": 1, "title": "ann"]]
                        query = "bo"
                    } else if newValue == "eve," {
                        people = people + [["id": 2, "title": "eve"]]
                    } else if newValue == "a" { query = "A" }
                    else if newValue == "A," { people = [["id": 1, "title": "A"]] }
                    else if newValue == "ann," { people = [["id": 1, "title": "ann"]] }
                }
                TextField("Other")
            }
        "#;
        let seen = Heard::default();
        let told = seen.clone();
        let look = move |page: &Page, heard: &Heard| {
            let focused = read_aloud(page).into_iter().filter(|row| row.flags & screen_access::FOCUSED != 0);
            told.borrow_mut().push(format!("focus {}", focused.map(|Row { texts: [label, ..], .. }| label).collect::<Vec<_>>().join("+")));
            told.borrow_mut().push(people_told(page).join("+"));
            told.borrow_mut().extend(heard.borrow().last().cloned());
        };
        let read = |page: &Page, _: &Heard| assert!(page.handle("read", &[]));
        run_directed(source, [300., 200.], false, &[
            &|page, _| page.focus_field("t", false),
            &move |page, _| page.commit(first),
            &|_, _| {},
            &move |page, _| match first {
                "ann," => press(page, "tab"),
                "a" => page.commit(","),
                _ => (),
            },
            &read,
            &|page, heard| if first == "ann,bo" {
                look(page, heard);
                press(page, "ctrl-a");
                page.commit("eve,");
            },
            &|_, _| {},
            &read,
            &look,
        ]);
        let shown = seen.take();
        if first == "ann,bo" {
            assert_eq!(shown[1..3], ["ann", "query bo"], "{first}");
        }
        let last = &shown[shown.len() - 3..];
        assert_eq!(last[1..], [names.join("+"), "query ".to_owned()], "{first}");
        assert_eq!(first == "ann,", last[0] == "focus Other", "{first} {shown:?}");
    }
}
