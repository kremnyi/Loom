use super::looks::{Motion, SETTLED, Sent, Worn, at, holders, inside};
use super::{Node, Presenter, Snapshot, Style, Tree, snapped};
use loom_motion::{RIPPLE_FADE, RIPPLE_GROWTH, ripple_reach};
use loom_runtime::display::Rgba;
use std::time::Instant;

const CLIP: u32 = 4;
const DISC: u32 = 28;
const BORDER: u32 = 2;

#[derive(Clone, Copy)]
pub(crate) struct Touchdown {
    pub(crate) name: (u32, u32),
    pub(crate) serial: u32,
    pub(crate) point: [f64; 2],
}

pub(super) struct Wave {
    serial: u32,
    ids: [u64; 2],
    point: [f64; 2],
    size: [f64; 2],
    color: Rgba,
    ended: Option<Instant>,
}

impl Wave {
    pub(super) fn is_over(&self) -> bool {
        self.ended.is_some_and(|ended| ended.elapsed() >= SETTLED)
    }

    fn reach(&self) -> f64 {
        ripple_reach(self.point, self.size)
    }

    fn color(&self) -> Rgba {
        let [r, g, b, a] = self.color;
        [r, g, b, if self.ended.is_some() { 0. } else { a }]
    }
}

impl Presenter {
    pub(super) fn start_wave(&mut self, s: &Snapshot<'_, '_>, worn: &mut Worn, down: Touchdown, marks_buttons: bool, scale: f64) {
        if worn.waves.iter().any(|wave| wave.serial == down.serial) {
            return;
        }
        let Some(element) = s.layout.element(worn.instance as usize) else { return };
        let Ok(Some(color)) = s.layout.ripple_color(s.session, worn.instance, marks_buttons) else { return };
        let frame = snapped(s.layout.state_box(element).0, scale);
        if !(frame.width > 0. && frame.height > 0.) {
            return;
        }
        self.next += 2;
        let (ids, size) = ([self.next - 1, self.next], [frame.width, frame.height]);
        worn.waves.push(Wave { serial: down.serial, ids, point: down.point, size, color, ended: None });
    }
}

impl Worn {
    pub(super) fn end_waves(&mut self, tree: &mut Tree, serial: Option<u32>, sent: &mut Sent) {
        for wave in self.waves.iter_mut().filter(|wave| wave.ended.is_none() && Some(wave.serial) != serial) {
            wave.ended = Some(Instant::now());
            if let Some(at) = at(tree, wave.ids[1]) {
                tree.nodes[at].1.style.color = wave.color();
                sent.changed.push((wave.ids[1], Some(Motion::Vanish(RIPPLE_FADE, wave.color))));
            }
        }
    }

    pub(super) fn clear_waves(&mut self, tree: &mut Tree, is_leaving: bool, sent: &mut Sent) {
        self.waves.retain(|wave| {
            let is_gone = is_leaving || wave.is_over();
            if is_gone {
                tree.take_out(wave.ids[0], sent);
                sent.gone.extend(wave.ids);
            }
            !is_gone
        });
    }

    fn wave_place(&self, tree: &Tree, s: &Snapshot<'_, '_>, element: u32) -> Option<(usize, usize)> {
        let inside = inside(tree, s, element);
        let mut holder = holders(tree, &inside).into_iter().next()?;
        loop {
            let children = &tree.nodes[holder].1.children;
            let mut place = children.iter().position(|child| inside.contains(child))?;
            let mut deeper = None;
            while let Some(id) = children.get(place).filter(|id| inside.contains(id)) {
                let next = at(tree, *id)?;
                let node = &tree.nodes[next].1;
                if node.instance != self.instance || node.style.kind == BORDER {
                    break;
                }
                if !node.children.is_empty() && !self.waves.iter().any(|wave| wave.ids[0] == *id) {
                    deeper = Some(next);
                    break;
                }
                place += 1;
            }
            match deeper {
                Some(next) => holder = next,
                None => return Some((holder, place)),
            }
        }
    }

    pub(super) fn waves(&mut self, tree: &mut Tree, s: &Snapshot<'_, '_>, element: u32, scale: f64, old: &Tree, sent: &mut Sent) -> Option<()> {
        for wave in &self.waves {
            if at(tree, wave.ids[0]).is_some() {
                continue;
            }
            let (holder, place) = self.wave_place(tree, s, element)?;
            let (frame, radii, smooth) = s.layout.state_box(element);
            let frame = snapped(frame, scale);
            let inner = tree.nodes[holder].1.style.inner;
            let (reach, [width, height]) = (wave.reach(), wave.size);
            let [x, y] = [frame.x + wave.point[0] - reach, frame.y + wave.point[1] - reach];
            let plain = || Style { shift: inner, inner, ..Style::default() };
            let clip = Style { kind: CLIP, flags: u32::from(smooth), frame: [frame.x, frame.y, width, height], radii, ..plain() };
            let disc = Style { kind: DISC, frame: [x, y, reach * 2., reach * 2.], color: wave.color(), radii: [reach; 4], ..plain() };
            for (part, (style, children)) in [(clip, vec![wave.ids[1]]), (disc, Vec::new())].into_iter().enumerate() {
                let id = wave.ids[part];
                let node = Node { identity: self.identity, instance: self.instance, style, children, ..Node::default() };
                tree.add(id, node, ((self.identity, u32::MAX - 3 - part as u32, wave.serial), at(old, id)));
                sent.changed.push((id, (part == 1).then_some(Motion::Grow(RIPPLE_GROWTH, reach))));
            }
            tree.nodes[holder].1.children.insert(place, wave.ids[0]);
            sent.ordered.extend([tree.nodes[holder].0, wave.ids[0]]);
        }
        Some(())
    }
}
