use super::*;

const FIELDS: &str = r#"
    state one = ""
    state two = ""
    VStack(spacing: 0, alignment: .leading) {
        VStack(spacing: 0) {
            VStack(spacing: 0) {
                TextField("One", text: $one).id("first").frame(width: 200, height: 40).onChange { emit("first", newValue) }
                TextField("Two", text: $two).id("second").frame(width: 200, height: 40).onChange { emit("second", newValue) }
                Button("Done") { emit("done") }.frame(width: 200, height: 40)
            }
        }
        VStack(spacing: 0) {
            VStack(spacing: 0) {
                Rect().frame(width: 200, height: 80)
            }
        }
    }
"#;

fn selected(page: &Page) -> &'static str {
    let named = |id: &str| loom_bridge::with_page(page.0.id, |page| {
        let field = page.named_instance(id)? as usize;
        Some(page.focused_identity()? == page.session().instances()[field].identity)
    })
    .flatten()
    .unwrap_or(false);
    match [named("first"), named("second")] {
        [true, _] => "first",
        [_, true] => "second",
        _ => "none",
    }
}

fn pressed(secret: bool, is_inner: bool, y: f32) -> Vec<String> {
    let fields = if secret { FIELDS.replace("one).id", "one).secure().id").replace("two).id", "two).secure().id") } else { FIELDS.to_owned() };
    let typist = move |page: &Page| if is_inner { page.0.inner.borrow()[0].page.clone() } else { page.clone() };
    let host = if is_inner { r#"Media("one").fillWidth().fillHeight()"# } else { &fields };
    run(host, [200., 200.], &[
        &|page, heard| if is_inner { _ = embed(page, "one", &fields, heard, "") },
        &|page, _| typist(page).focus_field("first", false),
        &|page, _| presses(page, &["a"]),
        &|page, _| click(page, 20., y),
        &|page, heard| {
            let typist = typist(page);
            mark(heard, format!("focused {} keyboard {}", selected(&typist), typist.0.hands.editor().is_some()));
        },
        &|page, _| presses(page, &["b"]),
    ])
}

#[test]
fn a_press_far_from_a_field_the_page_focused_leaves_it_and_a_press_on_another_field_takes_the_keys() {
    let left = ["first a", "focused none keyboard false"].as_slice();
    let pressed_button = ["first a", "done", "focused none keyboard false"].as_slice();
    let moved = ["first a", "focused second keyboard true", "second b"].as_slice();
    for secret in [false, true] {
        for is_inner in [false, true] {
            for (y, expected) in [(170., left), (100., pressed_button), (60., moved)] {
                assert_eq!(pressed(secret, is_inner, y), expected, "secret {secret}, inner {is_inner}, press at {y}");
            }
        }
    }
}
