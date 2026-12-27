use super::waves::{Touchdown, Wave};
use super::{Node, Presenter, Sink, Style, Tree, find, is_root, row, send, snapped};
use loom_motion::{PRESS_DURATION, PRESS_SPRING_VALUES, RIPPLE_CONTROLS, fade_duration};
use loom_runtime::display::{StateLook, Touch};
use loom_runtime::page::Snapshot;
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ANIMATE: u32 = 11;
const FILL: u32 = 28;
const GROUP: u32 = 6;
const HAS_OPACITY: u32 = 64;
const HOSTED: u32 = 4 | 128;
pub(super) const SETTLED: Duration = Duration::from_millis(350);
const PLACE: u32 = (1 << 12) - 1;

#[derive(Clone, Copy)]
pub(super) enum Motion {
    Color(f64, [f64; 4]),
    Spring([f64; 6]),
    Fade(f64, f64),
    Grow(f64, f64),
    Vanish(f64, [f64; 4]),
}

pub(super) struct Worn {
    pub(super) identity: u64,
    pub(super) instance: u32,
    touch: Touch,
    look: StateLook,
    fill: Option<u64>,
    own: Option<Style>,
    groups: Vec<u64>,
    pub(super) waves: Vec<Wave>,
    left: Option<Instant>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Asked {
    pub(crate) names: [Option<(u32, u32)>; 2],
    pub(crate) down: Option<Touchdown>,
    pub(crate) flags: u32,
}

type Found = [Option<(u64, u32)>; 3];

impl Asked {
    fn found(&self, s: &Snapshot<'_, '_>) -> Found {
        let [hovered, pressed] = self.names;
        [hovered, pressed, self.down.map(|down| down.name)].map(|name| named(s, name))
    }

    fn touch(&self, found: &Found, identity: u64) -> (Touch, bool) {
        let [is_hovered, is_pressed, is_waving] = found.map(|other| other.is_some_and(|other| other.0 == identity));
        let is_set = |flag: u32| self.flags & flag != 0;
        let touch = Touch { is_hovered, is_pressed, marks_buttons: is_set(1), marks_hovered_buttons: is_set(2), stands_still: is_set(4) };
        (touch, is_hovered || is_pressed || is_waving)
    }
}

#[derive(Default)]
pub(super) struct Looks {
    pub(super) session: u64,
    asked: Asked,
    worn: Vec<Worn>,
}

#[derive(Default)]
pub(super) struct Sent {
    next: u64,
    pub(super) changed: Vec<(u64, Option<Motion>)>,
    pub(super) ordered: Vec<u64>,
    pub(super) gone: Vec<u64>,
}

fn named(s: &Snapshot<'_, '_>, name: Option<(u32, u32)>) -> Option<(u64, u32)> {
    let (node, ordinal) = name?;
    let list = s.session.instances();
    let same = (0..list.len()).filter(|&at| list[at].node.0 == node);
    let mut same = same.filter(|&at| row(list, at).map_or(0, |row| row.wrapping_add(1) << 12) == ordinal & !PLACE);
    same.nth((ordinal & PLACE) as usize).map(|at| (list[at].identity.0, at as u32))
}

fn matrix(scale: f64, [x, y]: [f64; 2]) -> [f64; 6] {
    [scale, 0., 0., scale, x * (1. - scale), y * (1. - scale)]
}

pub(super) fn at(tree: &Tree, id: u64) -> Option<usize> {
    tree.nodes.iter().position(|node| node.0 == id)
}

fn is_own_box(node: &Node, instance: u32, frame: [f64; 4]) -> bool {
    node.instance == instance
        && (matches!(node.style.kind, 1 | FILL) && node.style.flags & HOSTED == 0 || node.style.kind == 4 && node.style.flags & 128 == 0)
        && node.style.frame.iter().zip(frame).all(|(a, b)| (a - b).abs() < 1.)
}

pub(super) fn inside(tree: &Tree, s: &Snapshot<'_, '_>, element: u32) -> HashSet<u64> {
    let own = |node: &Node| s.layout.element(node.instance as usize).is_some_and(|e| e == element || s.layout.is_inside(e, element));
    tree.nodes.iter().filter(|(id, node)| !is_root(*id) && own(node)).map(|node| node.0).collect()
}

pub(super) fn holders(tree: &Tree, inside: &HashSet<u64>) -> Vec<usize> {
    let holds = |node: &Node| node.children.iter().any(|child| inside.contains(child));
    (0..tree.nodes.len()).filter(|&at| !inside.contains(&tree.nodes[at].0) && holds(&tree.nodes[at].1)).collect()
}

impl Tree {
    pub(super) fn take_out(&mut self, id: u64, sent: &mut Sent) {
        if let Some((parent, node)) = self.nodes.iter_mut().find(|(_, node)| node.children.contains(&id)) {
            node.children.retain(|child| *child != id);
            sent.ordered.push(*parent);
        }
    }

    fn forget(&mut self, gone: &[u64]) {
        if gone.is_empty() {
            return;
        }
        let mut places = self.nodes.iter().map(|node| !gone.contains(&node.0)).collect::<Vec<_>>().into_iter();
        self.places.retain(|_| places.next() == Some(true));
        self.nodes.retain(|node| !gone.contains(&node.0));
    }
}

impl Worn {
    fn color(&mut self, tree: &mut Tree, s: &Snapshot<'_, '_>, element: u32, scale: f64, old: &Tree, sent: &mut Sent) -> Option<()> {
        if self.look.fill.is_none() && self.fill.is_none() {
            return Some(());
        }
        let known = self.fill.and_then(|id| at(tree, id));
        let (frame, radii, smooth) = s.layout.state_box(element);
        let frame = snapped(frame, scale);
        let place = [frame.x, frame.y, frame.width, frame.height];
        let own = known.or_else(|| tree.nodes.iter().position(|(_, node)| is_own_box(node, self.instance, place)));
        if known.is_none() {
            self.own = own.map(|at| tree.nodes[at].1.style.clone());
        }
        let shown = |own: Option<&Style>| own.filter(|style| style.kind != 4 || style.flags & 2 != 0).map(|style| style.color);
        let clear = |[r, g, b, _]: [f64; 4]| [r, g, b, 0.];
        if let Some(at) = own {
            let id = tree.nodes[at].0;
            let style = &mut tree.nodes[at].1.style;
            let before = if known.is_some() { style.color } else { shown(self.own.as_ref()).unwrap_or(clear(self.look.fill?)) };
            let after = self.look.fill.or(shown(self.own.as_ref())).unwrap_or(clear(before));
            let from = if before[3] == 0. { clear(after) } else { before };
            style.color = after;
            style.flags |= if style.kind == 4 { 2 } else { 0 };
            self.fill = Some(id);
            if before != after {
                sent.changed.push((id, Some(Motion::Color(self.look.fade, from))));
            }
            return Some(());
        }
        let inside = inside(tree, s, element);
        let holder = holders(tree, &inside).into_iter().next()?;
        let last = self.fill.and_then(|id| at(old, id)).map(|at| clear(old.nodes[at].1.style.color));
        let color = self.look.fill.or(last).unwrap_or_default();
        let id = self.fill.unwrap_or_else(|| {
            sent.next += 1;
            sent.next
        });
        let mut style = Style { kind: FILL, flags: u32::from(smooth), frame: place, color, radii, ..Style::default() };
        style.shift = tree.nodes[holder].1.style.inner;
        let children = &mut tree.nodes[holder].1.children;
        let first = children.iter().position(|child| inside.contains(child))?;
        children.insert(first, id);
        let node = Node { identity: self.identity, instance: self.instance, style, ..Node::default() };
        tree.add(id, node, ((self.identity, u32::MAX - 1, 0), at(old, id)));
        self.fill = Some(id);
        sent.changed.push((id, Some(Motion::Color(self.look.fade, clear(color)))));
        sent.ordered.push(tree.nodes[holder].0);
        Some(())
    }

    fn group(&mut self, tree: &mut Tree, s: &Snapshot<'_, '_>, element: u32, before: StateLook, old: &Tree, sent: &mut Sent) -> Option<()> {
        let still = self.look.scale == 1. && self.look.opacity == 1.;
        if still && self.groups.is_empty() {
            return Some(());
        }
        let pivot = s.layout.press_pivot(element);
        let size = s.display.surface()?.0;
        let args = matrix(self.look.scale, pivot);
        let motions = |id: u64, sent: &mut Sent| {
            if self.look.scale != before.scale {
                sent.changed.push((id, Some(Motion::Spring(matrix(before.scale, pivot)))));
            }
            if self.look.opacity != before.opacity {
                sent.changed.push((id, Some(Motion::Fade(fade_duration(self.look.opacity < 1.), before.opacity))));
            }
        };
        let known: Vec<usize> = self.groups.iter().filter_map(|&id| at(tree, id)).collect();
        if !known.is_empty() {
            for at in known {
                let (id, node) = &mut tree.nodes[at];
                node.style.args = args;
                node.style.color[3] = self.look.opacity;
                motions(*id, sent);
            }
            return Some(());
        }
        let mut inside = inside(tree, s, element);
        inside.extend(self.fill.filter(|_| self.own.is_none()));
        let mut ids = std::mem::take(&mut self.groups).into_iter();
        for holder in holders(tree, &inside) {
            let (inner, children) = (tree.nodes[holder].1.style.inner, std::mem::take(&mut tree.nodes[holder].1.children));
            let mut kept: Vec<u64> = Vec::with_capacity(children.len());
            let mut open: Option<usize> = None;
            for child in children {
                if !inside.contains(&child) {
                    open = None;
                    kept.push(child);
                    continue;
                }
                if open.is_none() {
                    let id = ids.next().unwrap_or_else(|| {
                        sent.next += 1;
                        sent.next
                    });
                    let mut style = Style { kind: GROUP, flags: HAS_OPACITY, frame: [0., 0., size.width, size.height], args, shift: inner, inner, ..Style::default() };
                    style.color[3] = self.look.opacity;
                    let node = Node { identity: self.identity, instance: self.instance, style, ..Node::default() };
                    let key = (self.identity, u32::MAX - 2, self.groups.len() as u32);
                    tree.add(id, node, (key, at(old, id)));
                    self.groups.push(id);
                    kept.push(id);
                    open = Some(tree.nodes.len() - 1);
                }
                tree.nodes[open?].1.children.push(child);
            }
            tree.nodes[holder].1.children = kept;
            sent.ordered.push(tree.nodes[holder].0);
        }
        for &id in &self.groups {
            sent.changed.push((id, None));
            motions(id, sent);
            sent.ordered.push(id);
        }
        Some(())
    }

    fn undress(mut self, tree: &mut Tree, sent: &mut Sent) {
        self.clear_waves(tree, true, sent);
        for id in &self.groups {
            let Some(group) = at(tree, *id) else { continue };
            let inside = std::mem::take(&mut tree.nodes[group].1.children);
            if let Some((parent, node)) = tree.nodes.iter_mut().find(|(_, node)| node.children.contains(id)) {
                let place = node.children.iter().position(|child| child == id).unwrap_or(0);
                node.children.splice(place..=place, inside);
                sent.ordered.push(*parent);
            }
            sent.gone.push(*id);
        }
        if let Some(id) = self.fill {
            if let Some(own) = self.own {
                if let Some(at) = at(tree, id) {
                    let style = &mut tree.nodes[at].1.style;
                    (style.color, style.flags) = (own.color, own.flags);
                    sent.changed.push((id, None));
                }
            } else {
                tree.take_out(id, sent);
                sent.gone.push(id);
            }
        }
    }
}

impl Presenter {
    pub(super) fn dress(&mut self, tree: &mut Tree, s: &Snapshot<'_, '_>, scale: f64) -> Option<()> {
        if self.looks.session != s.session_id {
            let asked = self.looks.asked;
            self.looks = Looks { session: s.session_id, ..Looks::default() };
            let found = asked.found(s);
            self.wear(s, asked, &found, scale);
            for worn in &mut self.looks.worn {
                worn.touch = asked.touch(&found, worn.identity).0;
            }
        }
        if self.looks.worn.is_empty() {
            return Some(());
        }
        let mut worn = std::mem::take(&mut self.looks.worn);
        worn.retain(|worn| worn.left.is_none_or(|left| left.elapsed() < SETTLED));
        let list = s.session.instances();
        for worn in &mut worn {
            let Some(instance) = list.iter().position(|item| item.identity.0 == worn.identity) else {
                (worn.fill, worn.own) = (None, None);
                worn.groups.clear();
                worn.waves.clear();
                continue;
            };
            let Some(element) = s.layout.element(instance) else { continue };
            worn.instance = instance as u32;
            worn.look = s.layout.state_look(s.session, worn.instance, worn.touch).unwrap_or(StateLook::NONE);
            if worn.own.take().is_some() {
                worn.fill = None;
            }
            let (look, mut sent) = (worn.look, Sent { next: self.next, ..Sent::default() });
            worn.waves.retain(|wave| !wave.is_over());
            let _ = worn.color(tree, s, element, scale, &self.previous, &mut sent);
            let _ = worn.waves(tree, s, element, scale, &self.previous, &mut sent);
            let _ = worn.group(tree, s, element, look, &self.previous, &mut sent);
            self.next = sent.next;
        }
        self.looks.worn = worn;
        Some(())
    }

    fn wear(&mut self, s: &Snapshot<'_, '_>, asked: Asked, found: &Found, scale: f64) {
        self.looks.asked = asked;
        let mut all = std::mem::take(&mut self.looks.worn);
        for &(identity, instance) in found.iter().flatten() {
            if !all.iter().any(|worn| worn.identity == identity) {
                all.push(Worn {
                    identity, instance, touch: Touch::default(), look: StateLook::NONE,
                    fill: None, own: None, groups: Vec::new(), waves: Vec::new(), left: None,
                });
            }
        }
        if let Some((down, (identity, _))) = asked.down.zip(found[2])
            && let Some(worn) = all.iter_mut().find(|worn| worn.identity == identity)
        {
            self.start_wave(s, worn, down, asked.flags & 1 != 0, scale);
        }
        self.looks.worn = all;
    }

    fn touch(&mut self, s: &Snapshot<'_, '_>, asked: Asked, scale: f64) -> Option<Sent> {
        if self.looks.session != s.session_id {
            self.looks = Looks { session: s.session_id, ..Looks::default() };
        }
        let found = asked.found(s);
        if let Some(plan) = self.slide.as_ref().filter(|plan| plan.holds_views()) {
            let known = self.looks.worn.iter().map(|worn| worn.instance);
            let touched = known.chain(found.iter().flatten().map(|other| other.1));
            let mut elements = touched.filter_map(|instance| s.layout.element(instance as usize));
            if elements.any(|element| inside(&self.previous, s, element).iter().any(|&id| plan.holds(id))) {
                return None;
            }
        }
        self.wear(s, asked, &found, scale);
        let mut sent = Sent { next: self.next, ..Sent::default() };
        let mut tree = std::mem::take(&mut self.previous);
        for mut worn in std::mem::take(&mut self.looks.worn) {
            let (touch, is_touched) = asked.touch(&found, worn.identity);
            worn.end_waves(&mut tree, asked.down.map(|down| down.serial), &mut sent);
            worn.clear_waves(&mut tree, false, &mut sent);
            if is_touched {
                worn.left = None;
            } else if worn.left.is_some_and(|left| left.elapsed() >= SETTLED) {
                worn.undress(&mut tree, &mut sent);
                continue;
            }
            let before = worn.look;
            let is_new = touch != worn.touch;
            if is_new {
                worn.touch = touch;
                worn.look = s.layout.state_look(s.session, worn.instance, touch).unwrap_or(StateLook::NONE);
            }
            if let Some(element) = s.layout.element(worn.instance as usize) {
                let old = Tree::default();
                if is_new {
                    let _ = worn.color(&mut tree, s, element, scale, &old, &mut sent);
                }
                let _ = worn.waves(&mut tree, s, element, scale, &old, &mut sent);
                if is_new {
                    let _ = worn.group(&mut tree, s, element, before, &old, &mut sent);
                }
            }
            if !is_touched {
                if worn.fill.is_none() && worn.groups.is_empty() && worn.waves.is_empty() {
                    continue;
                }
                worn.left.get_or_insert_with(Instant::now);
            }
            self.looks.worn.push(worn);
        }
        tree.forget(&sent.gone);
        self.previous = tree;
        self.next = sent.next;
        Some(sent)
    }
}

fn animate(sink: Sink, ctx: usize, id: u64, motion: Motion) {
    let mut node = Node::default();
    match motion {
        Motion::Color(duration, from) => {
            (node.style.kind, node.style.color) = (1, from);
            node.style.args[0] = duration;
        }
        Motion::Spring(from) => {
            let [mass, stiffness, damping] = PRESS_SPRING_VALUES;
            (node.style.kind, node.style.args) = (2, from);
            node.style.radii = [mass, stiffness, damping, PRESS_DURATION];
        }
        Motion::Fade(duration, from) => {
            node.style.kind = 3;
            node.style.args[..2].copy_from_slice(&[duration, from]);
        }
        Motion::Grow(duration, reach) => {
            node.style.kind = 4;
            node.style.args[..2].copy_from_slice(&[duration, reach]);
            node.style.radii = RIPPLE_CONTROLS;
        }
        Motion::Vanish(duration, from) => {
            (node.style.kind, node.style.color) = (5, from);
            node.style.args[0] = duration;
        }
    }
    send(sink, ctx, ANIMATE, id, &node);
}

pub(crate) fn look(handle: u64, page: u64, asked: Asked, scale: f64, ctx: usize, sink: Sink) -> Option<bool> {
    let state = find::<Mutex<Presenter>>(handle)?;
    let mut state = state.try_lock().ok()?;
    let state = &mut *state;
    let stamp = state.stamp?;
    let sent = crate::with_page_snapshot(page, |s| {
        ((s.session_id, s.revision) == (stamp.0, stamp.1)).then(|| state.touch(&s, asked, scale)).flatten()
    })?;
    let Some(sent) = sent else {
        state.stamp = None;
        return Some(false);
    };
    if sent.changed.is_empty() && sent.ordered.is_empty() && sent.gone.is_empty() {
        return Some(true);
    }
    if state.slide.as_mut().is_some_and(|plan| !plan.find_again(&state.previous)) {
        state.slide = None;
    }
    let empty = Node::default();
    let node = |id: u64| state.previous.nodes.iter().find(|node| node.0 == id).map(|node| &node.1);
    send(sink, ctx, 1, 0, &empty);
    let mut painted = HashSet::new();
    for &(id, motion) in &sent.changed {
        if let Some(node) = node(id).filter(|_| painted.insert(id)) {
            send(sink, ctx, 2, id, node);
        }
        if let Some(motion) = motion {
            animate(sink, ctx, id, motion);
        }
    }
    let mut ordered = HashSet::new();
    for &id in sent.ordered.iter().rev() {
        if let Some(node) = node(id).filter(|_| ordered.insert(id)) {
            send(sink, ctx, 3, id, node);
        }
    }
    for id in sent.gone {
        send(sink, ctx, 4, id, &empty);
    }
    send(sink, ctx, 5, 0, &empty);
    Some(true)
}
