use super::super::tabs::Change;
use super::*;
use Event::*;
fn p(x: f64) -> Point {
    Point { x, y: 24. }
}
fn rect(i: usize) -> Frame {
    Frame {
        x: 4. + i as f64 * 98.,
        y: 4.,
        width: 98.,
        height: 40.,
    }
}
fn group(reorder: bool) -> Group {
    Group {
        geometry: Geometry {
            width: 400.,
            height: 48.,
            scale: 2.,
            ..Default::default()
        },
        settings: Settings {
            reorder,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn show(b: &mut Bar, g: Group, keys: &[u64], ids: &[&str]) {
    let items = (0..keys.len())
        .map(|i| Item {
            rest: rect(i),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    assert!(b.sync(g, keys, ids, &items));
}
fn bar(g: Group, elastic: bool) -> Bar {
    let mut b = Bar::new(elastic);
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    b
}
fn event(b: &mut Bar, now: f64, event: Event) {
    assert_eq!(b.batch(&[Timed { now, event }]), 1);
    b.resume()
}
fn marker(i: usize, t: Transition) -> Step {
    Step::Mark(
        Pill {
            frame: rect(i),
            lens: false,
            pill: true,
            plate: false,
            lifted: false,
        },
        t,
    )
}
const SLIDE: Transition = Transition::Spring(0.4);
const SETTLE: Transition = Transition::EaseOut(0.22);
#[test]
fn marker_follows_document() {
    let mut g = group(false);
    let mut b = bar(g, false);
    assert_eq!(b.steps, [Step::Attach, marker(0, Immediate)]);
    b.steps.clear();
    g.settings.selected = 2;
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(b.steps, [Step::Attach, marker(2, SLIDE)]);
    b.steps.clear();
    show(&mut b, g, &[3, 0, 1, 2], &["d", "a", "b", "c"]);
    assert_eq!(b.steps, [Step::Attach, marker(2, Immediate)]);
    g.settings.selected = 1;
    show(&mut b, g, &[0, 1, 2, 3, 4], &["a", "b", "c", "d", "e"]);
    let Step::Mark(p, t) = b.steps.last().unwrap() else {
        panic!()
    };
    assert_eq!(
        p.frame,
        Frame {
            x: 82.,
            width: 78.5,
            ..rect(0)
        }
    );
    assert_eq!(*t, Immediate);
    g.settings.hidden = true;
    b.steps.clear();
    show(&mut b, g, &[0, 1], &["a", "b"]);
    assert_eq!(b.steps, [Step::Attach]);
    g.settings.hidden = false;
    g.reduced = true;
    g.settings.selected = 0;
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(b.steps.last(), Some(&marker(0, Immediate)));
    g.settings.selected = 2;
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(b.steps.last(), Some(&marker(2, Immediate)));
}
#[test]
fn preview_then_select_or_repeat() {
    let mut b = bar(group(false), false);
    for repeated in [false, true] {
        event(&mut b, 1., Press(p(249.)));
        let lifted = Pill {
            frame: lifted(rect(2), false),
            lens: false,
            pill: true,
            plate: true,
            lifted: true,
        };
        assert_eq!(
            b.steps,
            [
                Step::Hold(true),
                Step::Pose(
                    2,
                    Pose {
                        offset: 0.,
                        scale: 1.15
                    },
                    SLIDE,
                    None
                ),
                Step::Mark(lifted, SLIDE),
                Step::Report(Report::Preview(2, true))
            ]
        );
        event(&mut b, 1., Drag(p(251.)));
        assert!(b.steps.is_empty());
        event(&mut b, 1., Release(p(249.)));
        let report = if repeated {
            Report::Repeat(2)
        } else {
            Report::Select(2, false)
        };
        assert_eq!(
            b.steps,
            [
                Step::Hold(false),
                Step::Pose(2, Pose::default(), SLIDE, None),
                marker(2, SLIDE),
                Step::Report(report),
                Step::Report(Report::Preview(-1, true))
            ]
        )
    }
}
#[test]
fn drag_follows_without_animation() {
    let mut b = bar(group(false), false);
    event(&mut b, 1., Press(p(53.)));
    event(&mut b, 2., Drag(p(102.)));
    assert_eq!(
        b.steps.last(),
        Some(&Step::Report(Report::Preview(1, false)))
    );
    event(&mut b, 2., Drag(p(102.)));
    assert!(b.steps.is_empty());
    event(&mut b, 2., Release(p(347.)));
    assert_eq!(
        &b.steps[4..],
        &[
            Step::Hold(false),
            Step::Pose(3, Pose::default(), SLIDE, None),
            marker(3, SLIDE),
            Step::Report(Report::Select(3, true)),
            Step::Report(Report::Preview(-1, true))
        ]
    );
}
#[test]
fn cancel_and_display_change() {
    assert_eq!([true, false].map(selecting), [SLIDE, Immediate]);
    for animated in [true, false] {
        let mut g = group(false);
        g.settings.selected = 1;
        let mut b = bar(g, false);
        event(&mut b, 1., Press(p(53.)));
        event(&mut b, 1., Cancel(animated));
        let t = selecting(animated);
        assert_eq!(
            b.steps,
            [
                Step::Hold(false),
                Step::Pose(0, Pose::default(), t, None),
                marker(1, t),
                Step::Report(Report::Preview(-1, animated))
            ]
        );
        event(&mut b, 2., Press(p(53.)));
        b.group.as_mut().unwrap().reduced = true;
        event(&mut b, 2., DisplayChanged);
        assert_eq!(
            b.steps,
            [
                Step::Hold(false),
                Step::Pose(0, Pose::default(), Immediate, None),
                marker(1, Immediate),
                Step::Report(Report::Preview(-1, false)),
                marker(1, Immediate)
            ]
        );
    }
}
#[test]
fn marker_matches_the_slot_after_insertion_and_with_overlap() {
    let mut g = group(false);
    g.settings.selected = 3;
    let mut b = bar(g, false);
    show(&mut b, g, &[0, 1, 2, 3, 4], &["a", "b", "c", "d", "e"]);
    let Some(Step::Mark(pill, Immediate)) = b.steps.last() else {
        panic!("expected an immediate marker update")
    };
    assert_eq!(pill.frame, Frame { x: 239., width: 78.5, ..rect(0) });
    g.settings.selected = 2;
    g.geometry.overlap = 10.;
    let b = bar(g, false);
    let Some(Step::Mark(pill, Immediate)) = b.steps.last() else {
        panic!("expected a marker on the overlapping tab")
    };
    assert_eq!(pill.frame, Frame { x: 195., width: 105.5, ..rect(0) });
}
#[test]
fn held_tab_carries_lands_then_follows_id() {
    for stable in [true, false] {
        let mut g = group(true);
        let mut b = bar(g, false);
        event(&mut b, 1., Press(p(53.)));
        event(&mut b, 2., Drag(p(200.)));
        let carried = lifted(Frame { x: 151., ..rect(0) }, false);
        assert_eq!(b.pickup, Some(0));
        assert!(b.steps.contains(&Step::Carry(carried)));
        b.batch(&[Timed {
            now: 2.,
            event: Release(p(200.)),
        }]);
        assert_eq!(
            b.steps,
            [
                Step::Grab(false),
                Step::Land(Pill::dropped(carried), SETTLE),
                Step::Hold(false),
                Step::Report(Report::Reorder(0, 1))
            ]
        );
        assert!(b.needs_resume());
        g.settings.selected = 1;
        show(
            &mut b,
            g,
            if stable { &[1, 0, 2, 3] } else { &[0, 1, 2, 3] },
            &["b", "a", "c", "d"],
        );
        b.resume();
        assert_eq!(b.pickup, Some(if stable { 0 } else { 1 }));
        assert_eq!(b.steps.contains(&Step::Lift(1)), !stable);
        assert!(
            b.steps
                .contains(&Step::Pose(1, Pose::default(), SETTLE, Some(49.)))
        );
        assert_eq!(b.steps.last(), Some(&marker(1, SETTLE)));
        event(&mut b, 3., DropPickup);
        assert_eq!(b.steps, [Step::Drop]);
        event(&mut b, 3., DropPickup);
        assert!(b.steps.is_empty());
    }
}
#[test]
fn outside_drop_and_reduced_motion() {
    assert_eq!([false, true].map(settling), [SETTLE, Immediate]);
    let mut g = group(true);
    let mut b = bar(g, false);
    event(&mut b, 1., Press(p(53.)));
    event(&mut b, 2., Drag(p(151.)));
    event(&mut b, 2., Release(p(-19.)));
    assert_eq!(b.state.selected(), 0);
    assert!(
        !b.steps
            .iter()
            .any(|e| matches!(e, Step::Report(Report::Reorder(..))))
    );
    g.reduced = true;
    let mut b = bar(g, false);
    event(&mut b, 1., Press(p(53.)));
    event(&mut b, 2., Drag(p(151.)));
    assert!(b.pickup.is_none());
    assert_eq!(b.steps.last(), Some(&marker(1, Immediate)));
    event(&mut b, 2., Release(p(151.)));
    assert_eq!(
        &b.steps[..3],
        &[
            Step::Grab(false),
            Step::Hold(false),
            Step::Report(Report::Reorder(0, 1))
        ]
    );
}
#[test]
fn answer_can_cancel_pickup() {
    let g = group(true);
    let mut b = bar(g, false);
    event(&mut b, 1., Press(p(347.)));
    b.batch(&[Timed {
        now: 2.,
        event: Drag(p(151.)),
    }]);
    assert!(b.needs_resume());
    show(&mut b, g, &[0, 1], &["a", "b"]);
    b.resume();
    assert!(b.state.gesture().is_none() && b.pickup.is_none());
    assert!(
        b.steps.contains(&Step::Grab(true))
            && b.steps.contains(&Step::Grab(false))
            && b.steps.contains(&Step::Hold(false))
    );
    assert!(!b.steps.contains(&Step::Lift(3)));
}
#[test]
fn elastic_stretch_until_release() {
    let mut b = bar(group(false), true);
    event(&mut b, 1., Press(p(53.)));
    let lift = b.state.bar_stretch(p(53.)).unwrap();
    assert_eq!(
        b.steps.last(),
        Some(&Step::Stretch(Some(lift), Some(Spring::Lift)))
    );
    let point = Point { x: 55., y: 30. };
    event(&mut b, 1., Drag(point));
    assert_eq!(b.steps[0], Step::Stretch(b.state.bar_stretch(point), None));
    event(&mut b, 1., Release(point));
    assert_eq!(
        &b.steps[..2],
        &[Step::Stretch(None, Some(Spring::Drop)), Step::Hold(false)]
    );
    event(&mut b, 2., Press(p(53.)));
    b.group.as_mut().unwrap().reduced = true;
    event(&mut b, 2., Drag(point));
    assert_eq!(b.steps.first(), Some(&Step::Stretch(None, None)));
    assert_eq!(b.stretch, None);
    b.group.as_mut().unwrap().reduced = false;
    b.suppress_stretch = true;
    event(&mut b, 2., Drag(point));
    assert!(matches!(&b.steps[..], [Step::Mark(_, Immediate)]));
}
#[test]
fn glass_glows_and_follows_after_lift() {
    let mut b = bar(
        Group {
            lens: Lens::Glass,
            ..group(true)
        },
        true,
    );
    event(&mut b, 1., Press(p(53.)));
    let pull = |dx| Stretch::bar(Point { x: 400., y: 48. }, p(53.), p(53. + dx));
    assert!(b.steps.ends_with(&[
        Step::Stretch(Some(pull(0.)), Some(Spring::BarLift)),
        Step::Glow(Some(p(53.)))
    ]));
    event(&mut b, 1.2, Drag(p(55.2)));
    assert_eq!(b.steps.first(), Some(&Step::Glow(Some(p(55.)))));
    event(&mut b, 1.5, Drag(p(55.2)));
    assert_eq!(
        &b.steps[..2],
        &[
            Step::Stretch(Some(pull(2.)), Some(Spring::BarLift)),
            Step::Glow(Some(p(55.)))
        ]
    );
    event(&mut b, 2., Drag(p(151.)));
    assert_eq!(
        &b.steps[..5],
        &[
            Step::Stretch(Some(pull(98.)), Some(Spring::BarLift)),
            Step::Glow(Some(p(151.))),
            Step::Glow(None),
            Step::Stretch(None, Some(Spring::BarDrop)),
            Step::Grab(true)
        ]
    );
    assert!(!b.state.stretches());
}
#[test]
fn another_lens_ends_press() {
    let mut g = group(false);
    let mut b = bar(g, true);
    event(&mut b, 1., Press(p(151.)));
    b.steps.clear();
    g.lens = Lens::Native;
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(
        b.steps,
        [
            Step::Attach,
            Step::Stretch(None, None),
            Step::Hold(false),
            Step::Pose(1, Pose::default(), Immediate, None),
            Step::Mark(
                Pill {
                    frame: rect(0),
                    lifted: false,
                    lens: true,
                    pill: false,
                    plate: false
                },
                Immediate
            ),
            Step::Report(Report::Preview(-1, false))
        ]
    );
    assert!(!b.state.glass);
    g.lens = Lens::Flat;
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    event(&mut b, 2., Press(p(151.)));
    b.group.as_mut().unwrap().lens = Lens::Glass;
    event(&mut b, 2., Release(p(151.)));
    assert!(b.state.glass);
    assert!(b.steps.contains(&Step::Mark(
        Pill {
            frame: rect(1),
            lifted: false,
            lens: true,
            pill: false,
            plate: false
        },
        Immediate
    )));
}
#[test]
fn detached_group_starts_anew() {
    let g = Group {
        lens: Lens::Native,
        ..group(true)
    };
    let mut b = bar(g, false);
    event(&mut b, 1., Press(p(53.)));
    event(&mut b, 2., Drag(p(151.)));
    event(&mut b, 2., Detach);
    assert_eq!(
        b.steps,
        [
            Step::Pose(0, Pose::default(), Immediate, None),
            Step::Pose(1, Pose::default(), Immediate, None),
            Step::Grab(false),
            Step::Drop,
            Step::Hold(false)
        ]
    );
    assert_eq!(b.lens, None);
    show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(b.lens, Some(Lens::Native));
}
#[test]
fn carried_plate_uses_offsets() {
    for lens in [Lens::Native, Lens::Glass, Lens::Flat] {
        let mut b = bar(
            Group {
                lens,
                ..group(true)
            },
            false,
        );
        b.items[0].offset = Point { x: 3., y: 2. };
        event(&mut b, 1., Press(p(53.)));
        event(&mut b, 2., Drag(p(151.)));
        assert!(b.steps.contains(&Step::Carry(lifted(
            Frame {
                x: 105.,
                y: 6.,
                ..rect(1)
            },
            lens == Lens::Native
        ))));
    }
}
#[test]
fn leave_ends_press_once() {
    let mut b = bar(group(false), false);
    event(&mut b, 1., Press(p(151.)));
    b.steps.clear();
    b.leave();
    assert_eq!(b.steps[0], Step::Hold(false));
    assert!(
        b.steps
            .ends_with(&[Step::Report(Report::Preview(-1, false)), Step::Leave])
    );
    assert!(b.items.is_empty() && b.state.gesture().is_none());
    b.steps.clear();
    b.leave();
    assert!(b.steps.is_empty());
    assert!(!b.press(p(151.), 2.));
    show(&mut b, group(false), &[0, 1, 2, 3], &["a", "b", "c", "d"]);
    assert_eq!(b.steps, [Step::Attach, marker(0, Immediate)]);
}
#[test]
fn only_open_groups_inside_round_ends() {
    for locked in [false, true] {
        let mut g = group(false);
        let mut b = bar(g, false);
        assert!(b.hits(p(0.)));
        assert!(!b.hits(Point::default()));
        event(&mut b, 1., Press(p(151.)));
        b.steps.clear();
        g.locked = locked;
        g.settings.hidden = !locked;
        show(&mut b, g, &[0, 1, 2, 3], &["a", "b", "c", "d"]);
        assert!(b.steps.contains(&Step::Hold(false)));
        b.steps.clear();
        assert!(!b.press(p(151.), 2.));
        assert!(b.steps.is_empty());
    }
}
#[test]
fn changes_only_redraw_moved_items() {
    let mut b = bar(group(true), false);
    let none = Change::default();
    let selects = Change {
        selects: true,
        ..none
    };
    let rebuilds = Change {
        selects: true,
        rebuilds: true,
        cancels: true,
    };
    assert_eq!(
        b.state.refresh(none, false, false, || false),
        (false, Refresh::Follow(false))
    );
    assert_eq!(
        b.state.refresh(none, false, false, || true),
        (true, Refresh::Follow(false))
    );
    assert_eq!(
        b.state.refresh(selects, false, false, || false),
        (false, Refresh::Slide)
    );
    for (change, lens) in [(rebuilds, false), (none, true)] {
        assert_eq!(
            b.state.refresh(change, lens, false, || panic!()),
            (true, Refresh::Jump)
        )
    }
    assert_eq!(
        b.state.refresh(none, false, true, || panic!()),
        (false, Refresh::Follow(true))
    );
    event(&mut b, 1., Press(p(53.)));
    assert_eq!(
        b.state.refresh(selects, false, false, || panic!()),
        (false, Refresh::Follow(false))
    );
    event(&mut b, 2., Drag(p(151.)));
    assert_eq!(
        b.state.refresh(none, false, false, || panic!()),
        (false, Refresh::Follow(true))
    );
}
#[test]
fn poses_keep_offsets_and_placement() {
    let mut poses = Poses::default();
    assert!(!poses.set(0, None, None));
    assert!(poses.set(0, Some(1.), None));
    assert!(poses.set(0, None, Some(1.15)));
    assert!(!poses.set(0, Some(1.), Some(1.15)));
    assert_eq!(
        poses.pose(0),
        Pose {
            offset: 1.,
            scale: 1.15
        }
    );
    poses.set(1, Some(3.), None);
    let centers = [(0, 50.), (1, 150.)];
    poses.place(centers, 2.);
    assert!(poses.placed(centers, 2.));
    assert!(!poses.placed(centers, 1.));
    assert!(!poses.placed([(1, 151.)], 2.));
    assert!(!poses.placed([(2, 50.)], 2.));
    poses.keep(&[1]);
    assert_eq!(poses.pose(0), Pose::default());
    assert_eq!(poses.pose(1).offset, 3.);
    assert!(!poses.placed([(0, 50.)], 2.));
    poses.reset();
    assert_eq!(poses.pose(1), Pose::default());
    assert!(poses.placed([(1, 150.)], 2.));
}
#[test]
fn picks_item_as_shown() {
    let shown = [154., 54., 254., 354.];
    for reorder in [true, false] {
        let b = bar(group(reorder), false);
        assert_eq!(
            b.state.item(p(60.), &b.frames.layout(), |i| shown[i]),
            Some(usize::from(reorder))
        );
    }
    assert!(
        State::default()
            .item(p(0.), &Frames::default().layout(), |_| panic!())
            .is_none()
    )
}
const BAR_PULLS: [[[f64; 4]; 6]; 6] = [
    [[1.0463004, 1.0650296, 0., -0.4495], [1.0478864, 1.0634437, 0.0211458, 0.377], [1.0546077, 1.0567223, 1.4802083, -0.3045], [1.0425527, 1.0687773, -37.8589714, -7.1195], [1.0424961, 1.068834, 37.843112, 7.1195], [1.055665, 1.055665, 0., 0.]],
    [[1.0463004, 1.0650296, 0., -0.4495], [1.0478864, 1.0634437, 0.0211458, 0.377], [1.0546077, 1.0567223, 1.4802083, -0.3045], [1.046376, 1.0649541, -38.9294792, -7.1195], [1.0386728, 1.0726572, 36.7726042, 7.1195], [1.055665, 1.055665, 0., 0.]],
    [[1.0374408, 1.05617, 0., -0.4495], [1.0390268, 1.0545841, 0.0251484, 0.377], [1.0457481, 1.0478627, 1.7603906, -0.3045], [1.0306912, 1.0629197, -44.0254834, -7.1195], [1.0306345, 1.0629763, 44.0066221, 7.1195], [1.0468054, 1.0468054, 0., 0.]],
    [[1.0374408, 1.05617, 0., -0.4495], [1.0390268, 1.0545841, 0.0251484, 0.377], [1.0457481, 1.0478627, 1.7603906, -0.3045], [1.0352791, 1.0583318, -45.553251, -7.1195], [1.0260466, 1.0675642, 42.4788545, 7.1195], [1.0468054, 1.0468054, 0., 0.]],
    [[1.0218078, 1.040537, 0., -0.4495], [1.0233938, 1.0389511, 0.0377604, 0.377], [1.0301151, 1.0322297, 2.6432292, -0.3045], [1.0055709, 1.056774, -61.3606771, -7.1195], [1.0055709, 1.056774, 61.3606771, 7.1195], [1.0311724, 1.0311724, 0., 0.]],
    [[1.0218078, 1.040537, 0., -0.4495], [1.0233938, 1.0389511, 0.0377604, 0.377], [1.0301151, 1.0322297, 2.6432292, -0.3045], [1.0125376, 1.0498072, -64.8440755, -7.1195], [0.9986041, 1.0637408, 57.8772786, 7.1195], [1.0311724, 1.0311724, 0., 0.]],
];
fn elastic_slots(width: f64, count: usize) -> Vec<Frame> {
    let edges: &[f64] = match (width as i64, count) {
        (280, 3) => &[4., 94.5, 185., 276.],
        (280, 4) => &[4., 72., 140., 208., 276.],
        (333, 3) => &[4., 112., 220.5, 329.],
        (333, 4) => &[4., 85., 166.5, 247.5, 329.],
        (500, 3) => &[4., 168., 332., 496.],
        (500, 4) => &[4., 127., 250., 373., 496.],
        _ => panic!("unexpected width {width} count {count}"),
    };
    edges
        .windows(2)
        .map(|w| Frame {
            x: w[0],
            y: 4.,
            width: w[1] - w[0],
            height: 40.,
        })
        .collect()
}
fn elastic_bar(width: f64, count: usize, selected: i64, elastic: bool, reorder: bool, lens: Lens) -> (Bar, Group, Vec<Frame>) {
    let frames = elastic_slots(width, count);
    let g = Group {
        geometry: Geometry {
            width,
            height: 48.,
            scale: 2.,
            ..Default::default()
        },
        settings: Settings {
            selected,
            reorder,
            hidden: false,
        },
        lens,
        ..Default::default()
    };
    let keys: Vec<u64> = (0..count as u64).collect();
    let ids = ["0", "1", "2", "3"];
    let items: Vec<Item> = frames
        .iter()
        .map(|&rest| Item {
            rest,
            ..Default::default()
        })
        .collect();
    let mut b = Bar::new(elastic);
    assert!(b.sync(g, &keys, &ids[..count], &items));
    (b, g, frames)
}
fn stretch_numbers(s: Stretch) -> [f64; 4] {
    [s.scale.x, s.scale.y, s.translation.x, s.translation.y]
}
fn assert_near(actual: [f64; 4], expected: [f64; 4]) {
    for (a, e) in actual.into_iter().zip(expected) {
        assert!((a - e).abs() <= 1e-6, "{actual:?} != {expected:?}");
    }
}
fn last_marker(steps: &[Step]) -> Frame {
    steps
        .iter()
        .rev()
        .find_map(|s| match s {
            Step::Mark(p, _) => Some(p.frame),
            _ => None,
        })
        .unwrap()
}
fn last_stretch(steps: &[Step]) -> (Option<Stretch>, Option<Spring>) {
    steps
        .iter()
        .rev()
        .find_map(|s| match *s {
            Step::Stretch(st, sp) => Some((st, sp)),
            _ => None,
        })
        .unwrap()
}
#[test]
fn two_axis_tracking_and_lens_compensation_across_bar_widths() {
    for lens in [Lens::Flat, Lens::Glass] {
        let glass = lens == Lens::Glass;
        for (row, (width, reached)) in [(280., [230.5, 242.]), (333., [274.75, 265.75]), (500., [390., 328.5])]
            .into_iter()
            .enumerate()
        {
            for count in [3, 4] {
                let (mut b, _, frames) = elastic_bar(width, count, 1, true, false, lens);
                let start = Point { x: center(frames[1]), y: 24. };
                event(&mut b, 1., Press(start));
                let (lifted, spring) = last_stretch(&b.steps);
                assert!(lifted.unwrap().scale.x > 1.);
                assert_eq!(spring, Some(if glass { Spring::BarLift } else { Spring::Lift }));
                let mut time = 10.;
                for (step, (dx, dy, middle)) in [
                    (0., -80., start.x),
                    (2., 70., start.x),
                    (140., -60., reached[count - 3]),
                    (-1000., -1000., center(frames[0])),
                    (1000., 1000., center(frames[count - 1])),
                    (0., 0., start.x),
                ]
                .into_iter()
                .enumerate()
                {
                    let point = Point { x: start.x + dx, y: start.y + dy };
                    event(&mut b, time, Drag(point));
                    let (shown, sp) = last_stretch(&b.steps);
                    let actual = stretch_numbers(shown.unwrap());
                    let expected = if glass {
                        assert_eq!(sp, Some(Spring::BarLift));
                        time += 3.;
                        BAR_PULLS[row * 2 + count - 3][step]
                    } else {
                        assert_eq!(sp, None);
                        stretch_numbers(Stretch::tracking(
                            Point { x: width, y: 48. },
                            Point { x: dx, y: dy },
                            4.,
                        ))
                    };
                    assert_near(actual, expected);
                    assert!(b.state.gesture().is_some() && b.pickup.is_none());
                    assert!(!b.steps.iter().any(|s| matches!(s, Step::Report(Report::Select(..)))));
                    if !glass {
                        assert!(expected[2].abs() < 24. && expected[3].abs() < 24.);
                        let f = last_marker(&b.steps);
                        let mid_x = f.x + f.width / 2.;
                        let mid_y = f.y + f.height / 2.;
                        assert!(((mid_x - middle) * expected[0] - expected[2] / 3.).abs() <= 1e-6);
                        assert!(((mid_y - 24.) * expected[1] - expected[3] / 3.).abs() <= 1e-6);
                    }
                }
                let target = Point { x: center(frames[count - 1]), y: 24. };
                event(&mut b, time, Release(target));
                assert_eq!(
                    last_stretch(&b.steps),
                    (None, Some(if glass { Spring::BarDrop } else { Spring::Drop }))
                );
                assert_eq!(b.state.selected(), count - 1);
                assert!(b.steps.contains(&Step::Report(Report::Select(count - 1, true))));
                assert!(!b.steps.iter().any(|s| matches!(s, Step::Report(Report::Reorder(..)))));
                event(&mut b, time, Release(target));
                assert!(b.steps.is_empty());
            }
        }
    }
}
#[test]
fn subthreshold_and_clamped_movement_updates_foreground_on_both_axes() {
    let (mut b, _, frames) = elastic_bar(333., 4, 0, true, false, Lens::Flat);
    let start = Point { x: center(frames[0]), y: 24. };
    event(&mut b, 1., Press(start));
    assert!(b.steps.contains(&Step::Report(Report::Preview(0, true))));
    for (dx, dy) in [(0., -100.), (2., 100.), (-1000., 100.), (-1100., -200.)] {
        event(&mut b, 5., Drag(Point { x: start.x + dx, y: start.y + dy }));
        let pull = stretch_numbers(last_stretch(&b.steps).0.unwrap());
        let f = last_marker(&b.steps);
        assert!((((f.x + f.width / 2.) - 44.5) * pull[0] - pull[2] / 3.).abs() <= 1e-6);
        assert!((((f.y + f.height / 2.) - 24.) * pull[1] - pull[3] / 3.).abs() <= 1e-6);
        assert_ne!(pull[3], 0.);
    }
    event(&mut b, 5., Release(Point { x: -1100., y: -200. }));
    assert_eq!(last_stretch(&b.steps), (None, Some(Spring::Drop)));
    assert!(b.steps.contains(&Step::Report(Report::Repeat(0))));
    assert!(b.steps.contains(&Step::Report(Report::Preview(-1, true))));
    let (mut b, _, frames) = elastic_bar(333., 4, 1, true, false, Lens::Flat);
    let start = Point { x: center(frames[0]), y: 24. };
    event(&mut b, 1., Press(start));
    assert!(b.steps.contains(&Step::Report(Report::Preview(0, true))));
    let pulled = Point { x: start.x + 2., y: start.y - 100. };
    event(&mut b, 10., Drag(pulled));
    assert_near(
        stretch_numbers(last_stretch(&b.steps).0.unwrap()),
        stretch_numbers(Stretch::tracking(Point { x: 333., y: 48. }, Point { x: 2., y: -100. }, 4.)),
    );
    event(&mut b, 10., Release(pulled));
    assert_eq!(last_stretch(&b.steps), (None, Some(Spring::Drop)));
    assert!(b.steps.contains(&Step::Report(Report::Select(0, false))));
    assert!(b.steps.contains(&Step::Report(Report::Preview(-1, true))));
    event(&mut b, 10., Release(pulled));
    assert!(b.steps.is_empty());
}
#[test]
fn opt_in_does_not_stretch_non_elastic_or_reorder_selection() {
    for (elastic, reorder) in [(false, false), (false, true), (true, true)] {
        let (mut b, _, frames) = elastic_bar(333., 4, 1, elastic, reorder, Lens::Flat);
        event(&mut b, 1., Press(Point { x: center(frames[0]), y: 24. }));
        assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(..))));
        event(&mut b, 1.1, Drag(Point { x: center(frames[3]), y: 24. }));
        assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(..))));
        assert!(b.state.gesture().is_some() && b.pickup.is_none());
        event(&mut b, 1.1, Release(Point { x: center(frames[3]), y: 24. }));
        assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(..))));
        assert_eq!(b.state.selected(), 3);
        assert!(b.steps.contains(&Step::Report(Report::Select(3, true))));
    }
}
#[test]
fn animated_and_immediate_cancellation_and_new_press_cleanup() {
    for animated in [false, true] {
        let (mut b, _, frames) = elastic_bar(333., 4, 2, true, false, Lens::Flat);
        event(&mut b, 1., Press(Point { x: center(frames[0]), y: 24. }));
        event(&mut b, 10., Drag(Point { x: 200., y: -100. }));
        assert!(b.stretch.is_some());
        event(&mut b, 10., Cancel(animated));
        assert_eq!(
            last_stretch(&b.steps),
            (None, animated.then_some(Spring::Drop))
        );
        assert_eq!(b.state.selected(), 2);
        event(&mut b, 10., Cancel(false));
        assert_eq!(b.stretch, None);
        event(&mut b, 10., Release(Point { x: 200., y: -100. }));
        assert!(b.steps.is_empty());
        event(&mut b, 20., Press(Point { x: center(frames[0]), y: 24. }));
        event(&mut b, 30., Drag(Point { x: 200., y: -100. }));
        assert!(b.state.gesture().is_some());
        event(&mut b, 40., Press(Point { x: center(frames[3]), y: 24. }));
        assert!(b.state.gesture().is_some());
        assert_near(
            stretch_numbers(last_stretch(&b.steps).0.unwrap()),
            stretch_numbers(Stretch::tracking(Point { x: 333., y: 48. }, Point::default(), 4.)),
        );
        assert!(b.steps.contains(&Step::Report(Report::Preview(3, true))));
        event(&mut b, 40., Cancel(false));
        assert!(b.state.gesture().is_none() && b.stretch.is_none());
        assert_eq!(b.state.selected(), 2);
    }
}
#[test]
fn structural_changes_after_release_remove_remaining_spring() {
    for change in ["resize", "replace", "hidden", "motion", "leave"] {
        let (mut b, mut g, frames) = elastic_bar(333., 4, 1, true, false, Lens::Flat);
        let items: Vec<Item> = frames
            .iter()
            .map(|&rest| Item {
                rest,
                ..Default::default()
            })
            .collect();
        event(&mut b, 1., Press(Point { x: center(frames[0]), y: 24. }));
        event(&mut b, 10., Drag(Point { x: 200., y: -100. }));
        event(&mut b, 10., Release(Point { x: center(frames[3]), y: 24. }));
        assert_eq!(last_stretch(&b.steps), (None, Some(Spring::Drop)));
        assert_eq!(b.stretch, Some(Stretch::default()));
        g.settings.selected = 3;
        b.steps.clear();
        match change {
            "resize" => {
                g.geometry.width = 400.;
                assert!(b.sync(g, &[0, 1, 2, 3], &["0", "1", "2", "3"], &items));
            }
            "replace" => {
                assert!(b.sync(g, &[4, 1, 2, 3], &["4", "1", "2", "3"], &items));
            }
            "hidden" => {
                g.settings.hidden = true;
                assert!(b.sync(g, &[0, 1, 2, 3], &["0", "1", "2", "3"], &items));
            }
            "motion" => {
                b.group.as_mut().unwrap().reduced = true;
                event(&mut b, 10., DisplayChanged);
            }
            "leave" => b.leave(),
            _ => unreachable!(),
        }
        assert_eq!(last_stretch(&b.steps), (None, None), "{change}");
        assert_eq!(b.stretch, None, "{change}");
        assert!(b.state.gesture().is_none(), "{change}");
    }
}
#[test]
fn reduce_motion_prevents_stretch_and_release_spring_after_reuse() {
    let (mut b, _, frames) = elastic_bar(333., 4, 1, true, false, Lens::Flat);
    event(&mut b, 1., Press(Point { x: center(frames[0]), y: 24. }));
    event(&mut b, 1., Cancel(false));
    event(&mut b, 1., Release(Point { x: center(frames[0]), y: 24. }));
    b.group.as_mut().unwrap().reduced = true;
    event(&mut b, 2., Press(Point { x: center(frames[0]), y: 24. }));
    assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(Some(_), _))));
    event(&mut b, 20., Drag(Point { x: 1000., y: -1000. }));
    assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(Some(_), _))));
    let f = last_marker(&b.steps);
    assert_eq!(f.height, 40.);
    assert_eq!(f.y + f.height / 2., 24.);
    event(&mut b, 23., Release(Point { x: center(frames[3]), y: 24. }));
    assert!(!b.steps.iter().any(|s| matches!(s, Step::Stretch(_, Some(_)))));
    assert_eq!(b.state.selected(), 3);
}
