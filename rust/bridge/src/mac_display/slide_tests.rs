use super::{Style, open, present, slide};
use crate::page::{Output, motion_tests, step};
use loom_runtime::layout::tree::Kind;

const BOUND_OFFSET: &str = "4c4f4f4d0400030001790723666630303030000101030000000002110003110005020a000390030b0003a01f000c0003e40003000a000390030b0003a00601000100000700";
const BOUND_GEOMETRY: &str = "4c4f4f4d04000300016707236666303030300001010000000002110003110005020a000390030b0003a01f000c0003e50003000a000390030b0003a00601000100000700";
const UNBOUND: &str = "4c4f4f4d040002000723666630303030000000000002110003110005010a000390030b0003a01f000c00020a000390030b0003a00601000100000700";
const PAGE: &str = "4c4f4f4d040002000723666630303030000000000002110003110005010a0003c8010b0003f02e000c00020a0003c8010b0003900301000100000700";

extern "C" fn accept(_: usize, _: u32, _: u64, _: u64, _: u32, _: &Style, _: *const u8, _: usize, _: *const u64, _: usize) -> bool {
    true
}

fn on_a_page(body: impl Fn(u64, u32, &dyn Fn(f64) -> Option<bool>)) {
    on(PAGE, body);
}

fn on(document: &str, body: impl Fn(u64, u32, &dyn Fn(f64) -> Option<bool>)) {
    let page = motion_tests::page(document);
    let id = open();
    assert_eq!(present(id.id, page, 2., 0, accept), Some(1));
    let scroll = crate::with_page_snapshot(page, |s| s.session.instances().iter().position(|one| one.kind == Kind::Scroll as u8)).flatten().unwrap() as u32;
    body(page, scroll, &|distance| slide::slide(id.id, page, scroll, distance, 2., 0, accept));
    assert!(crate::free(id.id) && crate::free(page));
}

#[test]
fn a_fresh_page_can_be_pulled_over_its_edge() {
    on_a_page(|_, _, slide| {
        assert_eq!([-2., -40., -182.5, 0.].map(slide), [Some(true); 4]);
    });
}

#[test]
fn a_fresh_page_never_slides_into_what_is_not_drawn() {
    on_a_page(|_, _, slide| {
        assert_eq!([0.5, 40.].map(slide), [Some(false); 2]);
        assert_eq!(slide(-40.), Some(true));
        assert_eq!(slide(0.5), Some(false));
    });
}

fn scroll_on(page: u64, scroll: u32, looks_ahead: bool) {
    let mut packet = motion_tests::packet(None, Some(scroll));
    packet[60] = if looks_ahead { 16 } else { 0 };
    assert_eq!(step(page, Some(&packet), Output::Host).state, crate::DONE);
}

#[test]
fn a_page_that_moved_on_waits_for_its_next_picture() {
    on_a_page(|page, scroll, slide| {
        scroll_on(page, scroll, true);
        assert_eq!(slide(-1.), Some(false));
    });
}

#[test]
fn away_from_its_edges_a_page_slides_only_as_far_as_it_looked_ahead() {
    for (looks_ahead, expected) in [(false, [0., 0.]), (true, [f64::NEG_INFINITY, 480.])] {
        on_a_page(|page, scroll, _| {
            scroll_on(page, scroll, looks_ahead);
            let range = crate::with_page_snapshot(page, |s| {
                let e = s.layout.element(scroll as usize)?;
                Some(s.layout.slides_freely(s.session, e, s.display.surface()?.0)?.1)
            });
            assert_eq!(range.flatten(), Some(expected));
        });
    }
}

#[test]
fn only_a_scroll_whose_place_is_written_to_the_state_takes_a_step_for_every_move() {
    for (document, free) in [(UNBOUND, 40), (BOUND_OFFSET, 0), (BOUND_GEOMETRY, 0)] {
        on(document, |_, _, slide| assert_eq!((1..=40).filter(|&at| slide(-f64::from(at)) == Some(true)).count(), free));
    }
}
