use super::{Scene, Stage};
use gpui::{Bounds, Pixels};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gap {
    pub(super) id: u64,
    pub(super) area: Bounds<Pixels>,
    pub(super) opacity: f64,
    pub(super) is_lost: bool,
    item: usize,
    depth: usize,
}

impl Stage {
    pub(super) fn open_gap(&mut self, id: u64, area: Bounds<Pixels>, opacity: f64, is_straight: bool) {
        let Some(area) = self.clips.last().map(|clip| area.intersect(clip)).filter(|area| opacity > 0. && !area.is_empty()) else { return };
        let is_lost = !is_straight || self.layers.is_open() || self.parts.is_open() || !self.groups.is_empty() || self.blend.is_some();
        let (item, depth) = (self.frame.items.len(), self.depth());
        match self.frame.gaps.iter_mut().find(|gap| gap.id == id) {
            Some(gap) => gap.is_lost = true,
            None => self.frame.gaps.push(Gap { id, area, opacity, is_lost, item, depth }),
        }
    }

    pub(super) fn gaps_inside(&self) -> impl Iterator<Item = Bounds<Pixels>> {
        let depth = self.depth();
        self.frame.gaps.iter().filter(move |gap| gap.depth > depth).map(|gap| gap.area)
    }

    pub(super) fn shift_gaps(&mut self, start: usize) {
        let depth = self.depth();
        let moves = |gap: &&mut Gap| gap.item > start || gap.item == start && gap.depth > depth;
        self.frame.gaps.iter_mut().filter(moves).for_each(|gap| gap.item += 1);
    }

    pub(super) fn settle_gaps(&mut self, keeps: bool) {
        let depth = self.depth();
        for gap in self.frame.gaps.iter_mut().filter(|gap| gap.depth > depth) {
            gap.depth = depth;
            gap.is_lost |= !keeps;
        }
    }

    pub(super) fn drop_gaps(&mut self) {
        let depth = self.depth();
        self.frame.gaps.retain(|gap| gap.depth <= depth);
    }

    pub(super) fn rewind_gaps(&mut self, start: usize) {
        self.frame.gaps.retain(|gap| gap.item < start);
    }
}

impl Scene {
    pub(super) fn gaps(&self) -> &[Gap] {
        self.frame.as_deref().map_or(&[], |frame| &frame.gaps)
    }

    pub(super) fn between(&self, [after, before]: [u64; 2]) -> Option<Range<usize>> {
        let end = self.items().len();
        if after == 0 && before == 0 {
            return Some(0..end);
        }
        if self.gaps().iter().any(|gap| gap.is_lost) {
            return None;
        }
        let at = |id, edge| if id == 0 { Some(edge) } else { self.gaps().iter().find(|gap| gap.id == id).map(|gap| gap.item) };
        let range = at(after, 0)?..at(before, end)?;
        (range.start <= range.end && range.end <= end).then_some(range)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Scene, begin, end, layer::{loom_fade_begin, loom_fade_end, loom_round_begin, loom_round_end}, loom_group_begin, loom_group_end, loom_quad, loom_shadow, rect, reset, stage};
    use crate::desktop::{glass::set_window_effects, media::tests::exclusive};

    fn drawn(has_effects: bool, draw: impl FnOnce()) -> Scene {
        reset();
        begin(rect(0., 0., 200., 200.), 1.);
        set_window_effects(has_effects);
        draw();
        end()
    }

    fn block(x: f32) {
        loom_quad(x, 0., 20., 20., 0., 0., 0., 0., 0xff0000ff, 0., 0);
    }

    fn gap(id: u64, x: f32, opacity: f64) {
        stage(|s| s.open_gap(id, rect(x, 0., 20., 20.), opacity, true));
    }

    fn at(scene: &Scene, id: u64) -> Option<usize> {
        scene.between([0, id]).map(|range| range.end)
    }

    #[test]
    fn a_gap_stays_between_the_same_steps_when_corners_are_cut_around_it() {
        let _guard = exclusive();
        let rounded = |has_effects| drawn(has_effects, || {
            block(0.);
            gap(1, 0., 1.);
            loom_round_begin();
            gap(2, 0., 1.);
            loom_shadow(0., 0., 40., 40., 0., 0., 0., 0., 0., 0., 4., 0., false, 0x0000_00ff);
            gap(3, 0., 1.);
            loom_round_end(0., 0., 40., 40., 12., 12., 12., 12., false);
            gap(4, 0., 1.);
        });
        let scene = rounded(true);
        assert_eq!([1, 2, 3, 4].map(|id| at(&scene, id)), [1, 2, 3, scene.items().len()].map(Some));
        assert!(scene.items().len() > 3);
        assert_eq!(at(&rounded(false), 1), None);
    }

    #[test]
    fn a_view_in_a_faded_group_keeps_the_opacity_that_the_group_does_not_apply() {
        let _guard = exclusive();
        let faded = |x| drawn(true, || {
            assert!(loom_fade_begin());
            block(0.);
            gap(1, x, 1.);
            if !loom_fade_end(0.5) {
                block(0.);
                gap(1, x, 0.5);
            }
        });
        for (x, items, opacity) in [(0., 3, 1.), (50., 1, 0.5)] {
            let scene = faded(x);
            assert_eq!((scene.items().len(), scene.gaps()[0].opacity), (items, opacity));
            assert!(at(&scene, 1).is_some());
        }
    }

    #[test]
    fn a_page_is_not_cut_in_a_group_or_at_a_slot_drawn_twice() {
        let _guard = exclusive();
        let twice = drawn(true, || [0., 30.].into_iter().for_each(|x| gap(1, x, 1.)));
        let grouped = drawn(true, || {
            assert!(loom_group_begin(0., 0., 40., 40., true));
            gap(1, 0., 1.);
            assert!(loom_group_end(1, 0.5));
        });
        let unseen = drawn(true, || gap(1, 300., 1.));
        assert_eq!([&twice, &grouped, &unseen].map(|scene| at(scene, 1)), [None; 3]);
        assert_eq!([twice, grouped, unseen].map(|scene| scene.gaps().len()), [1, 1, 0]);
    }
}
