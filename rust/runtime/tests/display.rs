#![forbid(unsafe_code)]
use loom_runtime::binary::DecodeProfile;
use loom_runtime::display::{Display, Grid, Ink, Op, Rgba, Scene, Step, Theme};
use loom_runtime::document::decode;
use loom_runtime::layout::box_model::Size;
use loom_runtime::layout::engine::TextAnswer;
use loom_runtime::layout::page::{PageLayout, TextHost, TextItem};
use loom_runtime::model::Trust;
use loom_runtime::session::Session;

const PAGE: &[u8] = include_bytes!("../../../Tests/Fixtures/format/format.v9.loomb");

struct Lines;

impl TextHost for Lines {
    fn text(&mut self, item: TextItem<'_>, _: f64) -> TextAnswer {
        TextAnswer {
            size: Size {
                width: item.text.len() as f64 * 8.0,
                height: 16.0,
            },
            reusable: true,
        }
    }

    fn image(&mut self, _: &str) -> Size {
        Size { width: 16.0, height: 16.0 }
    }
}

fn hex(rgb: u32, alpha: f64) -> Rgba {
    let part = |shift: u32| (rgb >> shift & 255) as f64 / 255.0;
    [part(16), part(8), part(0), alpha]
}

fn close(theme: &mut Theme, name: &str, want: Rgba, within: f64) {
    let ink = theme.ink(name, false);
    let got = theme.rgba(ink.shown().unwrap_or_else(|| panic!("{name} has no colour")));
    let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() <= within);
    assert!(near, "{name}: {got:?} against {want:?}");
}

#[test]
fn tokens_literals_and_themed_colors_resolve() {
    let mut day = Theme::standard(false);
    let mut night = Theme::standard(true);
    close(&mut day, "accent", hex(0x2481cc, 1.0), 0.0);
    close(&mut night, "red|#11223380", hex(0x112233, 128.0 / 255.0), 0.0);
    close(&mut day, "red|#11223380", hex(0xff3b30, 1.0), 0.0);
    close(&mut day, "#ff000080@=0.5", hex(0xff0000, 0.5), 0.0);
    close(&mut day, "systemBlue", hex(0x007aff, 1.0), 0.0);
    let missing = day.ink("missing", false);
    assert_eq!(missing, Ink::UNKNOWN);
    assert_eq!(day.color(missing, "white"), [1.0; 4]);
    assert_eq!(day.ink("missing.darker", false), Ink::UNKNOWN);
    assert_eq!(day.color(Ink::NONE, "nothing"), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn shades_and_mixes_use_the_shared_color_math() {
    let mut day = Theme::standard(false);
    for (name, rgb, alpha) in [
        ("red.darker", 0xd93229, 1.0),
        ("accent+clear~0.5", 0x2481cc, 0.5),
        ("black+white@0.5~0.5", 0x555555, 0.75),
        ("mix(red,blue,0.25)", 0xcd486f, 1.0),
        ("mixhsb(red,blue,0.5)", 0xda45ff, 1.0),
    ] {
        close(&mut day, name, hex(rgb, alpha), 0.01);
    }
    let [light, dark] = [&mut day, &mut Theme::standard(true)].map(|theme| {
        let ink = theme.ink("mix(background,text,0.5)", false);
        theme.color(ink, "mix(background,text,0.5)")
    });
    assert_ne!(light, dark);
    let faded = day.ink("mix(#000000,#ffffff,0.5)@0.5", false);
    assert!((day.color(faded, "faded mix")[3] - 0.5).abs() <= 0.01);
    for name in ["mix(nope,text,0.25)", "mixhsb(text,nope,0.25)", "text+nope~0.25"] {
        assert_eq!(day.ink(name, false), Ink::UNKNOWN, "{name}");
    }
}

#[test]
fn a_clear_color_paints_only_where_it_is_an_operand() {
    let mut day = Theme::standard(false);
    assert_eq!(day.ink("clear", false), Ink::NONE);
    let ink = day.ink("clear", true);
    assert_eq!(day.rgba(ink), [0.0; 4]);
    assert_eq!(day.ink("", true), Ink::NONE);
}

#[test]
fn a_display_list_keeps_its_buffers_and_leaves_out_what_is_not_seen() {
    let document = decode(PAGE, DecodeProfile::Bundled).unwrap();
    let mut session = Session::open(document, Trust::App).unwrap();
    let mut page = PageLayout::default();
    let viewport = Size { width: 400.0, height: 700.0 };
    page.show(&mut session, &mut Lines, viewport).unwrap();
    let mut display = Display::default();
    page.display(viewport, Grid::default(), &mut display);
    assert!(display.is_complete());
    assert!(display.ops.iter().any(|op| matches!(op, Op::Text { .. })));
    let whole = display.ops.clone();
    let held = (display.ops.as_ptr(), display.layers.as_ptr());
    page.display(viewport, Grid::default(), &mut display);
    assert_eq!(display.ops, whole);
    assert_eq!((display.ops.as_ptr(), display.layers.as_ptr()), held);
    let sliver = Size { width: 400.0, height: 1.0 };
    page.display(sliver, Grid::default(), &mut display);
    assert!(display.ops.len() < whole.len());
    for layer in &display.layers {
        assert!(layer.frame.y < 1.0 && layer.frame.y + layer.frame.height > 0.0);
    }
}

#[test]
fn flattened_transparent_groups_keep_inherited_foreground_in_display_and_scene() {
    let raw: Vec<u8> = "4c4f4f4d0400050005696e6e65720723303066663030056f75746572072366663030303000000000000603000100000501001300011200050201000300010000050300130001120005040201021100030a0003140b000314ae000302000200000203040500000700"
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let document = decode(&raw, DecodeProfile::Bundled).unwrap();
    let mut session = Session::open(document, Trust::App).unwrap();
    let mut page = PageLayout::default();
    let viewport = Size { width: 200.0, height: 200.0 };
    page.show(&mut session, &mut Lines, viewport).unwrap();
    let expected = [hex(0x00ff00, 1.0), hex(0xff0000, 1.0)];
    let mut display = Display::default();
    page.display(viewport, Grid::default(), &mut display);
    let shown: Vec<Rgba> = display.ops.iter().filter_map(|op| match *op {
        Op::Text { color, .. } => Some(color),
        _ => None,
    }).collect();
    assert_eq!(shown, expected);
    let mut scene = Scene::default();
    page.scene(viewport, Grid::default(), &mut scene);
    let painted: Vec<Rgba> = scene.commands.iter().filter_map(|cmd| match cmd.step {
        Step::Content(Op::Text { color, .. }) => Some(color),
        _ => None,
    }).collect();
    assert_eq!(painted, expected);
}
