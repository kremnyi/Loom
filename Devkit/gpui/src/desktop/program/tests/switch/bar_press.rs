use super::*;
use super::super::super::guest::FIELD_KEEPS_FOCUS;

const OUTER: &str = r#"
    state name = ""
    state code = ""
    VStack(spacing: 0) {
        Media("bar").frame(width: 400, height: 50)
        TextField("Name", text: $name).frame(width: 400, height: 40).onChange { emit("name", newValue) }
        TextField("Code", text: $code).secure().frame(width: 400, height: 40).onChange { emit("code", newValue) }
        Spacer()
    }.frame(width: 400, height: 300)
"#;

fn press_on_the_bar(declines: bool, host_keeps: bool, field: Option<f32>) {
    let head = if declines { "meta acceptsFocus = false\n" } else { "" };
    let bar = format!("{head}HStack {{ Rect().frame(width: 40, height: 40).onTap {{ emit(\"done\") }} }}.frame(width: 400, height: 50)");
    let heard = run(OUTER, [400., 300.], &[
        &|page, heard| _ = embed(page, "bar", &bar, heard, ""),
        &|page, _| if let Some(y) = field { click(page, 200., y) },
        &|page, _| if field.is_some() { presses(page, &["a"]) },
        &|page, _| {
            page.pointer(0, [200., 25.], 0, 0, 0);
            FIELD_KEEPS_FOCUS.set(host_keeps);
            page.pointer(1, [200., 25.], 0, 1, 0);
            page.pointer(2, [200., 25.], 0, 1, 0);
            FIELD_KEEPS_FOCUS.set(false);
        },
        &|page, _| if field.is_some() { presses(page, &["b"]) },
    ]);
    let expected: Vec<String> = match field {
        Some(y) => {
            let name = if y < 90. { "name" } else { "code" };
            vec![format!("{name} a"), "done".into(), format!("{name} ab")]
        }
        None => vec!["done".into()],
    };
    assert_eq!(heard, expected, "declines {declines} host keeps {host_keeps} field {field:?}");
}

const FIELDS: [Option<f32>; 3] = [None, Some(70.), Some(110.)];

#[test]
fn a_button_of_a_page_that_takes_no_focus_is_tapped_while_the_host_keeps_the_focus() {
    for field in FIELDS {
        press_on_the_bar(true, true, field);
    }
}

#[test]
fn a_button_of_a_page_that_takes_focus_is_tapped_while_the_host_keeps_the_focus() {
    press_on_the_bar(false, true, None);
}

#[test]
fn a_button_of_a_page_that_takes_no_focus_is_tapped_when_the_host_says_nothing() {
    for field in FIELDS {
        press_on_the_bar(true, false, field);
    }
}
