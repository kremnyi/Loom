use super::{Node, Planes, ROOTS, Style, Tree, UPPER_ROOT, is_root, tree::Place};
use loom_motion::element_transition::Pose;
use loom_runtime::display::{Effect, ExitSample, Scene, Step};
use loom_runtime::hashing::Map;
use loom_runtime::model::Frame;
use std::{collections::HashSet, ops::Range};

const OWN: u64 = 1 << 63;
const KEPT: u32 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Spot {
    End(u32),
    Before,
}

struct Part {
    plane: usize,
    nodes: Vec<usize>,
    is_new: bool,
    holder: Option<usize>,
}

struct Leaf<'a> {
    at: usize,
    spot: Spot,
    sample: &'a ExitSample,
    entered: Option<Pose>,
    parts: Vec<Part>,
}

#[derive(Default)]
pub(super) struct Leaving<'a> {
    leaves: Vec<Leaf<'a>>,
    next: usize,
}

pub(super) struct Left {
    id: u64,
    plane: usize,
    holder: u64,
    nodes: Range<usize>,
}

fn spot(sample: &ExitSample, scene: &Scene) -> (usize, Spot) {
    if let Some(before) = sample.before {
        return (before, Spot::Before);
    }
    let body = &scene.commands[..scene.body()];
    let host = sample.host.and_then(|host| {
        body.iter().enumerate().rev().find_map(|(at, command)| match command.step {
            Step::Group { effect: Effect::Clip(_) | Effect::Opacity(_) | Effect::Blur(_), end } if command.element == host => {
                Some((at, end as usize, command.instance))
            }
            _ => None,
        })
    });
    match host {
        Some((at, ..)) if sample.sinks => (at + 1, Spot::Before),
        None if sample.sinks => (0, Spot::Before),
        Some((_, end, instance)) => (end, Spot::End(instance)),
        None => (body.len(), Spot::Before),
    }
}

fn plane_of(root: u64, planes: usize) -> usize {
    let plane = ROOTS.iter().position(|&known| known == root).unwrap_or_else(|| (UPPER_ROOT - root) as usize + ROOTS.len() - 1);
    if plane < planes { plane } else { 0 }
}

fn parts(id: u64, former: &Tree, planes: usize, parents: &mut Map<u64, u64>) -> Vec<Part> {
    let left = former.left.iter().filter(|left| left.id == id);
    let mut parts: Vec<_> = left
        .map(|left| Part { plane: left.plane, nodes: left.nodes.clone().collect(), is_new: false, holder: None })
        .collect();
    if !parts.is_empty() {
        return parts;
    }
    let Some(&(_, start, end)) = former.exits.iter().find(|exit| exit.0 == id) else { return parts };
    let mut nodes: Vec<_> = (start as usize..end as usize).filter(|&at| at < former.nodes.len()).collect();
    let mut at = 0;
    while !former.left.is_empty()
        && let Some(&node) = nodes.get(at)
    {
        let held = former.left.iter().filter(|left| left.holder == former.nodes[node].0);
        nodes.extend(held.flat_map(|left| left.nodes.clone()));
        at += 1;
    }
    if planes == 1 {
        return vec![Part { plane: 0, nodes, is_new: true, holder: None }];
    }
    if parents.is_empty() {
        parents.extend(former.nodes.iter().flat_map(|(id, node)| node.children.iter().map(move |&child| (child, *id))));
    }
    for at in nodes {
        let around = std::iter::successors(Some(former.nodes[at].0), |id| parents.get(id).copied()).take(former.nodes.len());
        let plane = around.last().filter(|&root| is_root(root)).map_or(0, |root| plane_of(root, planes));
        match parts.iter_mut().find(|part| part.plane == plane) {
            Some(part) => part.nodes.push(at),
            None => parts.push(Part { plane, nodes: vec![at], is_new: true, holder: None }),
        }
    }
    parts
}

impl<'a> Leaving<'a> {
    pub(super) fn of(scene: &'a Scene, former: &Tree, planes: usize) -> Self {
        let mut parents = Map::default();
        let mut leaves: Vec<_> = scene
            .exits
            .samples
            .iter()
            .filter_map(|sample| {
                let parts = parts(sample.id, former, planes, &mut parents);
                let (at, spot) = spot(sample, scene);
                let entered = former.entered.iter().find(|entered| entered.0 == sample.id).map(|entered| entered.1);
                (!parts.is_empty()).then_some(Leaf { at, spot, sample, entered, parts })
            })
            .collect();
        leaves.sort_by_key(|leaf| (leaf.at, leaf.spot == Spot::Before));
        Self { leaves, next: 0 }
    }

    pub(super) fn waits(&self, at: usize) -> bool {
        self.leaves.get(self.next).is_some_and(|leaf| leaf.at <= at)
    }

    pub(super) fn open(
        &mut self,
        at: usize,
        has_closed: bool,
        tree: &mut Tree,
        planes: &mut Planes,
        groups: &[(usize, usize, usize)],
        canvas: Frame,
        reserve: &mut impl FnMut(u64, u32) -> Option<(Place, u64)>,
        stencils: &std::collections::HashMap<usize, usize>,
    ) -> Option<()> {
        while let Some(leaf) = self.leaves.get_mut(self.next).filter(|leaf| leaf.at <= at && (has_closed || leaf.spot != Spot::Before)) {
            self.next += 1;
            let ends = |instance: u32| {
                let mut open = groups[1..].iter().rev().take_while(|group| group.0 == at);
                open.find(|group| tree.nodes.get(group.1).is_some_and(|(_, node)| node.instance == instance))
            };
            let inside = match leaf.spot {
                Spot::End(instance) => ends(instance),
                Spot::Before => None,
            };
            let &(_, around, plane) = inside.or(groups.last())?;
            for part in &mut leaf.parts {
                let parent = if part.plane == plane {
                    Some(around)
                } else if part.plane >= ROOTS.len() {
                    Some(part.plane)
                } else if part.plane != 0 && plane == 0 {
                    planes.under(tree, groups, part.plane, reserve)?
                } else {
                    Some(around)
                };
                let Some(parent) = parent.filter(|&parent| tree.nodes[parent].1.style.kind != super::DISPLACEMENT) else { continue };
                let (pose, turn) = leaf.sample.since(leaf.entered);
                let mut style = Style { kind: 6, flags: 64, ..Style::default() };
                style.rect(canvas);
                style.color[3] = pose.opacity.min(1.);
                style.args = [turn.a, turn.b, turn.c, turn.d, turn.tx, turn.ty];
                if !style.args.iter().chain(&style.color).all(|v| v.is_finite()) {
                    continue;
                }
                let kind = 1000 * part.plane as u32;
                let (place, id) = reserve(leaf.sample.id | OWN, kind + 6)?;
                tree.add(id, Node { instance: u32::MAX, style, ..Node::default() }, place);
                tree.push_child(parent, id)?;
                if stencils.get(&parent).is_some_and(|&start| at < start) {
                    tree.nodes[parent].1.style.args[0] += 1.;
                }
                part.holder = Some(tree.nodes.len() - 1);
                if pose.blur_radius > 0. && pose.blur_radius.is_finite() {
                    let mut style = Style { kind: 8, ..Style::default() };
                    style.rect(canvas);
                    style.args[0] = pose.blur_radius;
                    let (place, id) = reserve(leaf.sample.id | OWN, kind + 8)?;
                    tree.add(id, Node { instance: u32::MAX, style, ..Node::default() }, place);
                    tree.push_child(tree.nodes.len() - 2, id)?;
                    part.holder = Some(tree.nodes.len() - 1);
                }
            }
        }
        Some(())
    }

    pub(super) fn fill(self, scene: &Scene, former: &Tree, tree: &mut Tree) {
        let parts = self.leaves.into_iter().flat_map(|leaf| {
            let id = leaf.sample.id;
            leaf.parts.into_iter().filter_map(move |part| Some((id, part.holder?, part)))
        });
        let mut taken: Option<HashSet<usize>> = None;
        let mut ordinal = 0;
        for (id, holder, mut part) in parts {
            if part.is_new {
                let taken = taken.get_or_insert_with(|| tree.places.iter().filter_map(|place| place.1).collect());
                part.nodes.retain(|&at| taken.insert(at));
            }
            let matched = former.matched.iter().filter(|matched| matched.0 == id);
            if !scene.exits.skipped.is_empty() {
                let skipped: HashSet<_> = matched.clone().filter(|matched| scene.exits.skipped.contains(&(id, matched.2))).map(|matched| matched.1).collect();
                part.nodes.retain(|&at| !skipped.contains(&former.nodes[at].0));
            }
            tree.matched.extend(matched);
            tree.entered.extend(former.entered.iter().find(|entered| entered.0 == id && tree.entered.iter().all(|known| known.0 != id)));
            let own: HashSet<_> = part.nodes.iter().map(|&at| former.nodes[at].0).collect();
            let inner: HashSet<_> = part.nodes.iter().flat_map(|&at| &former.nodes[at].1.children).copied().collect();
            let start = tree.nodes.len();
            for &at in &part.nodes {
                let (id, node) = &former.nodes[at];
                let mut node = Node { identity: 0, instance: u32::MAX, is_leaving: true, ..node.clone() };
                node.children.retain(|child| own.contains(child));
                if !inner.contains(id) {
                    node.style.shift = [0.; 2];
                    let _ = tree.push_child(holder, *id);
                }
                tree.add(*id, node, ((OWN, KEPT, ordinal), Some(at)));
                ordinal += 1;
            }
            tree.left.push(Left { id, plane: part.plane, holder: tree.nodes[holder].0, nodes: start..tree.nodes.len() });
        }
    }
}

impl Tree {
    pub(super) fn remember(&mut self, scene: &Scene, marks: &[u32]) {
        for source in &scene.exits.sources {
            let (Some(&start), Some(&end)) = (marks.get(source.start), marks.get(source.end)) else { continue };
            if start == end {
                continue;
            }
            self.exits.push((source.id, start, end));
            self.entered.extend(source.entered.map(|pose| (source.id, pose)));
            for (range, element) in &source.matched {
                let (Some(&start), Some(&end)) = (marks.get(range.start), marks.get(range.end)) else { continue };
                let nodes = self.nodes[start as usize..end as usize].iter();
                self.matched.extend(nodes.map(|(id, _)| (source.id, *id, *element)));
            }
        }
    }
}
