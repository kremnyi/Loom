use super::{Asked, LoomBridgeAnswer, Mutex, Node, Presenter, Style, Touchdown, find, is_root, look, open, present};
use loom_runtime::display::{StateLook, Touch};
use loom_runtime::layout::tree::Kind;
use std::cell::RefCell;

const PAGE: &str = include_str!("../../../runtime/tests/fixtures/state-looks.txt");
const TITLES: [&str; 9] = ["Send", "Plain", "Small", "Dim", "Off", "Wave", "Row 0", "Row 1", "Row 2"];
const HOVER: [f64; 4] = [1., 136. / 255., 0., 1.];
const PRESS: [f64; 4] = [1., 0., 0., 1.];

thread_local! {
    static SENT: RefCell<Vec<(u32, u64, Style)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn keep(_: usize, event: u32, id: u64, _: u64, _: u32, style: &Style, _: *const u8, _: usize, _: *const u64, _: usize) -> bool {
    SENT.with_borrow_mut(|sent| sent.push((event, id, style.clone())));
    true
}

struct Stage {
    page: u64,
    display: LoomBridgeAnswer,
}

impl Stage {
    fn new() -> Self {
        let page = crate::page::motion_tests::page(PAGE.trim());
        let display = open();
        assert_eq!(present(display.id, page, 2., 0, keep), Some(1));
        SENT.take();
        Self { page, display }
    }

    fn row(&self, title: &str) -> (u32, u32) {
        let place = TITLES.iter().position(|known| *known == title).unwrap();
        crate::with_page_snapshot(self.page, |s| {
            let list = s.session.instances();
            let at = (0..list.len()).filter(|&at| list[at].kind == Kind::HStack as u8).nth(place).unwrap();
            (list[at].node.0, super::name(list, at))
        })
        .unwrap()
    }

    fn touch(&self, hovered: Option<&str>, pressed: Option<&str>) -> Vec<(u32, u64, Style)> {
        let names = [hovered, pressed].map(|title| title.map(|title| self.row(title)));
        assert_eq!(look(self.display.id, self.page, Asked { names, ..Asked::default() }, 2., 0, keep), Some(true));
        SENT.take()
    }

    fn nodes(&self) -> Vec<(u64, Node)> {
        let state = find::<Mutex<Presenter>>(self.display.id).unwrap();
        let state = state.lock().unwrap();
        state.previous.nodes.clone()
    }

    fn holder(&self, id: u64) -> Node {
        self.nodes().into_iter().find(|(_, node)| node.children.contains(&id)).unwrap().1
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        crate::free(self.display.id);
        crate::free(self.page);
    }
}

fn events(sent: &[(u32, u64, Style)]) -> Vec<u32> {
    sent.iter().map(|event| event.0).collect()
}

#[test]
fn a_hovered_box_changes_only_its_own_color() {
    let stage = Stage::new();
    let before = stage.nodes();
    let sent = stage.touch(Some("Send"), None);
    assert_eq!(events(&sent), [1, 2, 11, 5]);
    assert_eq!((sent[1].2.color, sent[1].1), (HOVER, sent[2].1));
    assert_eq!((sent[2].2.kind, sent[2].2.args[0]), (1, 0.15));
    assert_eq!(sent[2].2.color, before.iter().find(|node| node.0 == sent[1].1).unwrap().1.style.color);
    assert!(stage.touch(Some("Send"), None).is_empty());
    assert_eq!(stage.touch(Some("Send"), Some("Send"))[1].2.color, PRESS);
    assert_eq!(stage.touch(Some("Send"), None)[1].2.color, HOVER);
    stage.touch(None, None);
    assert!(stage.nodes() == before);
}

#[test]
fn a_row_without_a_box_gets_one_under_its_content() {
    let stage = Stage::new();
    let count = stage.nodes().len();
    let sent = stage.touch(Some("Plain"), None);
    assert_eq!(events(&sent), [1, 2, 11, 3, 5]);
    let (id, style) = (sent[1].1, &sent[1].2);
    assert_eq!((style.kind, style.color, style.radii), (28, [0., 1., 0., 1.], [6.; 4]));
    assert_eq!(style.frame[2..], [120., 40.]);
    let holder = stage.holder(id);
    let place = holder.children.iter().position(|child| *child == id).unwrap();
    let label = &stage.nodes().into_iter().find(|node| node.0 == holder.children[place + 1]).unwrap().1;
    assert!(label.style.frame[0] >= style.frame[0] && label.style.frame[1] >= style.frame[1]);
    let sent = stage.touch(None, None);
    assert_eq!((events(&sent), sent[1].2.color), (vec![1, 2, 11, 5], [0., 1., 0., 0.]));
    std::thread::sleep(std::time::Duration::from_millis(360));
    let sent = stage.touch(None, None);
    assert_eq!((events(&sent), sent[2].1, stage.nodes().len()), (vec![1, 3, 4, 5], id, count));
}

#[test]
fn a_pressed_button_shrinks_or_dims_as_a_whole() {
    let stage = Stage::new();
    for (text, scale, opacity) in [("Small", 0.8, 1.), ("Dim", 1., 0.6)] {
        let sent = stage.touch(None, Some(text));
        assert_eq!(events(&sent), [1, 2, 11, 3, 3, 5]);
        let style = &sent[1].2;
        assert_eq!((style.kind, style.args[0], style.args[3], style.color[3]), (6, scale, scale, opacity));
        let group = stage.nodes().into_iter().find(|node| node.0 == sent[1].1).unwrap().1;
        let inside: Vec<_> = stage.nodes().into_iter().filter(|node| group.children.contains(&node.0)).collect();
        let frame = inside[0].1.style.frame;
        assert!(inside.len() == 2 && frame[2..] == [120., 40.]);
        for (axis, size) in [(0, 120.), (1, 40.)] {
            let middle = frame[axis] + size / 2.;
            assert!((middle * scale + style.args[4 + axis] - middle).abs() < 1e-9);
        }
        let sent = stage.touch(None, None);
        assert_eq!(events(&sent), [1, 2, 11, 5]);
        assert_eq!((sent[1].2.args[..4].to_vec(), sent[1].2.color[3]), (vec![1., 0., 0., 1.], 1.));
    }
}

#[test]
fn the_next_frame_keeps_the_look_and_sends_nothing_for_it() {
    let stage = Stage::new();
    for (hovered, pressed) in [(Some("Send"), None), (Some("Plain"), None), (Some("Row 1"), Some("Small")), (None, Some("Dim"))] {
        stage.touch(hovered, pressed);
        let before = stage.nodes();
        let state = find::<Mutex<Presenter>>(stage.display.id).unwrap();
        state.lock().unwrap().stamp.as_mut().unwrap().1 = u64::MAX;
        drop(state);
        assert_eq!(present(stage.display.id, stage.page, 2., 0, keep), Some(0));
        assert!(SENT.take().is_empty());
        let mut after = stage.nodes();
        let mut before = before;
        before.sort_by_key(|node| node.0);
        after.sort_by_key(|node| node.0);
        assert!(before == after);
    }
}

#[test]
fn a_view_that_is_off_and_a_page_without_a_touch_stay_as_they_are() {
    let stage = Stage::new();
    let before = stage.nodes();
    assert!(stage.touch(Some("Off"), Some("Off")).iter().all(|event| event.2.color != [0., 0., 1., 1.]));
    drop(stage);
    let stage = Stage::new();
    assert!(stage.touch(None, None).is_empty() && stage.nodes().len() == before.len());
}

#[test]
fn a_row_of_a_list_is_found_by_its_name() {
    let stage = Stage::new();
    let places = ["Row 0", "Row 1", "Row 2"].map(|text| {
        let sent = stage.touch(Some(text), None);
        let box_ = sent.iter().find(|event| event.0 == 2 && event.2.color == [1., 1., 0., 1.]).unwrap();
        box_.2.frame[1]
    });
    assert!(places[0] < places[1] && places[1] < places[2]);
    assert!(stage.nodes().iter().all(|(id, node)| is_root(*id) || node.identity != 0));
}

#[test]
fn a_button_is_marked_only_when_the_app_asks_for_it() {
    let stage = Stage::new();
    let (node, ordinal) = stage.row("Dim");
    let looks = crate::with_page_snapshot(stage.page, |s| {
        let list = s.session.instances();
        let at = (0..list.len()).find(|&at| list[at].node.0 == node && super::name(list, at) == ordinal).unwrap() as u32;
        [false, true].map(|stands_still| {
            let touch = Touch { is_pressed: true, stands_still, ..Touch::default() };
            s.layout.state_look(s.session, at, touch).unwrap()
        })
    });
    assert_eq!(looks.unwrap(), [StateLook { opacity: 0.6, ..StateLook::NONE }, StateLook::NONE]);
}

#[test]
fn a_ripple_grows_under_the_content_fades_and_is_taken_away() {
    let stage = Stage::new();
    let count = stage.nodes().len();
    let name = stage.row("Wave");
    let play = |serial: Option<u32>| {
        let down = serial.map(|serial| Touchdown { name, serial, point: [30., 10.] });
        assert_eq!(look(stage.display.id, stage.page, Asked { names: [None, down.map(|_| name)], down, flags: 0 }, 2., 0, keep), Some(true));
        SENT.take()
    };
    let sent = play(Some(1));
    assert_eq!(events(&sent), [1, 2, 2, 11, 3, 3, 5]);
    let (clip, disc, grow, reach) = (&sent[1].2, &sent[2].2, &sent[3].2, 90f64.hypot(30.));
    assert_eq!((clip.kind, clip.radii, disc.kind, disc.color), (4, [8.; 4], 28, [0., 0., 1., 1.]));
    for (axis, point) in [(0, 30.), (1, 10.)] {
        assert!((disc.frame[axis] + reach - clip.frame[axis] - point).abs() < 1e-9 && disc.frame[axis + 2] == reach * 2.);
    }
    assert_eq!((grow.kind, grow.args[0], grow.args[1]), (4, 0.65, reach));
    let nodes = stage.nodes();
    let children = |id: u64| nodes.iter().find(|node| node.0 == id).unwrap().1.children.clone();
    assert_eq!(children(sent[1].1), [sent[2].1]);
    let around = stage.holder(sent[1].1).children;
    let place = around.iter().position(|child| *child == sent[1].1).unwrap();
    let kind = |id: u64| nodes.iter().find(|node| node.0 == id).unwrap().1.style.color;
    assert_eq!(kind(around[place + 1])[0], 16. / 255.);
    assert!(place > 0 && play(Some(1)).is_empty());

    let state = find::<Mutex<Presenter>>(stage.display.id).unwrap();
    state.lock().unwrap().stamp.as_mut().unwrap().1 = u64::MAX;
    drop(state);
    assert_eq!(present(stage.display.id, stage.page, 2., 0, keep), Some(0));
    assert!(SENT.take().is_empty());

    let again = play(Some(2));
    assert_eq!(events(&again), [1, 2, 11, 2, 2, 11, 3, 3, 5]);
    assert_eq!((again[1].1, again[1].2.color[3], again[2].2.kind, again[2].2.args[0]), (sent[2].1, 0., 5, 0.2));
    assert_eq!(events(&play(None)), [1, 2, 11, 5]);
    std::thread::sleep(std::time::Duration::from_millis(360));
    assert_eq!(events(&play(None))[..2], [1, 3]);
    assert_eq!(stage.nodes().len(), count);
}

#[test]
fn only_a_view_that_takes_a_ripple_gets_one() {
    let stage = Stage::new();
    for (title, marks, is_shown) in [("Send", false, false), ("Off", true, false), ("Wave", false, true)] {
        let name = stage.row(title);
        let down = Touchdown { name, serial: 1, point: [5., 5.] };
        look(stage.display.id, stage.page, Asked { names: [None; 2], down: Some(down), flags: u32::from(marks) }, 2., 0, keep);
        assert_eq!(SENT.take().iter().any(|event| event.0 == 11 && event.2.kind == 4), is_shown, "{title}");
    }
}

#[test]
fn another_session_of_the_page_keeps_the_look() {
    let stage = Stage::new();
    stage.touch(Some("Send"), Some("Small"));
    let shown = |stage: &Stage| {
        let nodes = stage.nodes();
        (nodes.iter().any(|node| node.1.style.color == HOVER), nodes.iter().any(|node| node.1.style.kind == 6 && node.1.style.args[0] == 0.8))
    };
    assert_eq!(shown(&stage), (true, true));
    let state = find::<Mutex<Presenter>>(stage.display.id).unwrap();
    let mut state = state.lock().unwrap();
    state.looks.session = u64::MAX;
    state.stamp.as_mut().unwrap().1 = u64::MAX;
    drop(state);
    present(stage.display.id, stage.page, 2., 0, keep);
    SENT.take();
    assert_eq!(shown(&stage), (true, true));
    stage.touch(None, None);
    assert_eq!(shown(&stage), (false, false));
}
