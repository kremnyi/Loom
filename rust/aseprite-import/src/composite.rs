use crate::{
    Cel, Document, Layer, Result,
    blend::{blend_slice, lay},
};

#[derive(Default)]
struct Node {
    shown: bool,
    picture: bool,
    parent: Option<usize>,
    children: Vec<usize>,
}
struct Tree {
    roots: Vec<usize>,
    nodes: Vec<Node>,
}

impl Tree {
    fn new(doc: &Document<'_>) -> Self {
        let mut parents: Vec<usize> = Vec::new();
        let mut nodes: Vec<Node> = Vec::with_capacity(doc.layers.len());
        let mut roots = Vec::new();
        for (i, layer) in doc.layers.iter().enumerate() {
            parents.truncate(layer.level as usize);
            let shown = layer.visible && parents.last().is_none_or(|&p| nodes[p].shown);
            let parent = if doc.groups {
                parents
                    .iter()
                    .rev()
                    .copied()
                    .find(|&p| doc.layers[p].kind == 1)
            } else {
                None
            };
            if let Some(p) = parent {
                nodes[p].children.push(i)
            } else {
                roots.push(i)
            }
            nodes.push(Node {
                shown,
                parent,
                ..Default::default()
            });
            parents.push(i);
        }
        for (i, layer) in doc.layers.iter().enumerate().rev() {
            if layer.kind == 1 {
                nodes[i].picture = layer.opacity != 255
                    || layer.blend != 0
                    || nodes[i].children.iter().any(|&j| {
                        if doc.layers[j].kind == 1 {
                            nodes[j].picture
                        } else {
                            doc.layers[j].blend != 0
                        }
                    });
            }
        }
        Self { roots, nodes }
    }
}

#[derive(Clone, Copy)]
struct Draw<'a> {
    cel: &'a Cel<'a>,
    source: &'a Cel<'a>,
}

type Item<'a> = (i32, i16, usize, Option<Draw<'a>>);

#[derive(Clone, Copy)]
enum Trace<'a> {
    Draw(usize, Draw<'a>),
    GroupOpen(usize),
    GroupClose,
}

struct Compositor<'a> {
    doc: &'a Document<'a>,
    palette: &'a [u32],
    palette_bg: [u32; 256],
    palette_fg: [u32; 256],
    tree: Tree,
    layers: Vec<Vec<Draw<'a>>>,
    active: Vec<bool>,
}
struct Area {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    opacity: f32,
}

impl<'a> Compositor<'a> {
    fn refresh_palette(&mut self, palette: &'a [u32]) {
        self.palette = palette;
        self.palette_bg = [0; 256];
        let len = palette.len().min(256);
        self.palette_bg[..len].copy_from_slice(&palette[..len]);
        self.palette_fg = self.palette_bg;
        if let Some(key) = self.doc.transparent {
            self.palette_fg[key as usize] = 0;
        }
    }
    fn draw(&self, draw: Draw<'_>, layer: &Layer<'_>, mode: u16, canvas: &mut [u32]) {
        let Draw { cel, source } = draw;
        let ox = i32::from(cel.x);
        let oy = i32::from(cel.y);
        let area = Area {
            left: (-ox).max(0),
            right: (self.doc.width as i32 - ox).min(source.width as i32),
            top: (-oy).max(0),
            bottom: (self.doc.height as i32 - oy).min(source.height as i32),
            opacity: cel.opacity as f32 / 255.0 * layer.opacity as f32 / 255.0,
        };
        if area.left >= area.right || area.top >= area.bottom {
            return;
        }
        match mode {
            0 => self.paint::<0>(draw, layer, &area, canvas),
            1 => self.paint::<1>(draw, layer, &area, canvas),
            2 => self.paint::<2>(draw, layer, &area, canvas),
            3 => self.paint::<3>(draw, layer, &area, canvas),
            4 => self.paint::<4>(draw, layer, &area, canvas),
            5 => self.paint::<5>(draw, layer, &area, canvas),
            6 => self.paint::<6>(draw, layer, &area, canvas),
            7 => self.paint::<7>(draw, layer, &area, canvas),
            8 => self.paint::<8>(draw, layer, &area, canvas),
            9 => self.paint::<9>(draw, layer, &area, canvas),
            10 => self.paint::<10>(draw, layer, &area, canvas),
            11 => self.paint::<11>(draw, layer, &area, canvas),
            12 => self.paint::<12>(draw, layer, &area, canvas),
            13 => self.paint::<13>(draw, layer, &area, canvas),
            14 => self.paint::<14>(draw, layer, &area, canvas),
            15 => self.paint::<15>(draw, layer, &area, canvas),
            16 => self.paint::<16>(draw, layer, &area, canvas),
            17 => self.paint::<17>(draw, layer, &area, canvas),
            18 => self.paint::<18>(draw, layer, &area, canvas),
            _ => self.paint::<19>(draw, layer, &area, canvas),
        }
    }
    fn paint<const MODE: u16>(
        &self,
        draw: Draw<'_>,
        layer: &Layer<'_>,
        area: &Area,
        canvas: &mut [u32],
    ) {
        let Draw { cel, source } = draw;
        let ox = i32::from(cel.x);
        let oy = i32::from(cel.y);
        let opacity = area.opacity;
        let bytes = &source.pixels;
        let columns = (area.right - area.left) as usize;
        let lut = if layer.background {
            &self.palette_bg
        } else {
            &self.palette_fg
        };
        for y in area.top..area.bottom {
            let from = y as usize * source.width + area.left as usize;
            let to = (oy + y) as usize * self.doc.width + (ox + area.left) as usize;
            let target = &mut canvas[to..to + columns];
            match self.doc.depth {
                32 => {
                    let rgba = bytes[from * 4..(from + columns) * 4].as_chunks::<4>().0;
                    blend_slice::<MODE, [u8; 4]>(target, rgba, opacity, |&pixel| {
                        u32::from_be_bytes(pixel)
                    });
                }
                16 => {
                    let pairs = bytes[from * 2..(from + columns) * 2].as_chunks::<2>().0;
                    blend_slice::<MODE, [u8; 2]>(target, pairs, opacity, |&[gray, alpha]| {
                        u32::from_be_bytes([gray, gray, gray, alpha])
                    });
                }
                _ => {
                    let keys = &bytes[from..from + columns];
                    blend_slice::<MODE, u8>(target, keys, opacity, |&key| lut[key as usize]);
                }
            }
        }
    }
    fn draw_bounds(&self, draw: Draw<'_>) -> Option<[usize; 4]> {
        let ox = i64::from(draw.cel.x);
        let oy = i64::from(draw.cel.y);
        let left = ox.max(0);
        let right = (ox + draw.source.width as i64).min(self.doc.width as i64);
        let top = oy.max(0);
        let bottom = (oy + draw.source.height as i64).min(self.doc.height as i64);
        (left < right && top < bottom).then_some([left as usize, top as usize, right as usize, bottom as usize])
    }
    fn group_bounds(&self, siblings: &[usize]) -> Option<[usize; 4]> {
        let mut bounds: Option<[usize; 4]> = None;
        for &index in siblings {
            if !self.active[index] {
                continue;
            }
            let node = &self.tree.nodes[index];
            let child = if node.children.is_empty() {
                let mut draw_bounds: Option<[usize; 4]> = None;
                for &draw in &self.layers[index] {
                    let Some(b) = self.draw_bounds(draw) else {
                        continue;
                    };
                    draw_bounds = Some(match draw_bounds {
                        Some([l, t, r, bt]) => [l.min(b[0]), t.min(b[1]), r.max(b[2]), bt.max(b[3])],
                        None => b,
                    });
                }
                draw_bounds
            } else {
                self.group_bounds(&node.children)
            };
            if let Some(b) = child {
                bounds = Some(match bounds {
                    Some([l, t, r, bt]) => [l.min(b[0]), t.min(b[1]), r.max(b[2]), bt.max(b[3])],
                    None => b,
                });
            }
        }
        bounds
    }
    fn collect_items(&self, siblings: &[usize], items: &mut Vec<Item<'a>>) {
        items.clear();
        self.collect_items_append(siblings, items);
    }
    fn collect_items_append(&self, siblings: &[usize], items: &mut Vec<Item<'a>>) {
        let start = items.len();
        let mut needs_sort = false;
        for (order, &index) in siblings.iter().enumerate() {
            if !self.active[index] {
                continue;
            }
            if self.tree.nodes[index].children.is_empty() {
                for &draw in &self.layers[index] {
                    let z = draw.cel.z;
                    needs_sort |= z != 0;
                    items.push((order as i32 + i32::from(z), z, index, Some(draw)));
                }
            } else {
                items.push((order as i32, 0, index, None));
            }
        }
        if needs_sort {
            items[start..].sort_by_key(|item| (item.0, item.1))
        }
    }
    fn append_trace(
        &self,
        index: usize,
        draw: Option<Draw<'a>>,
        out: &mut Vec<Trace<'a>>,
        items_buf: &mut Vec<Item<'a>>,
    ) {
        if let Some(draw) = draw {
            out.push(Trace::Draw(index, draw));
            return;
        }
        out.push(Trace::GroupOpen(index));
        let start = items_buf.len();
        self.collect_items_append(&self.tree.nodes[index].children, items_buf);
        let end = items_buf.len();
        for pos in start..end {
            let (_, _, child_index, child_draw) = items_buf[pos];
            self.append_trace(child_index, child_draw, out, items_buf);
        }
        items_buf.truncate(start);
        out.push(Trace::GroupClose);
    }
    fn match_trace(
        &self,
        index: usize,
        draw: Option<Draw<'a>>,
        expected: &[Trace<'a>],
        pos: &mut usize,
        items_buf: &mut Vec<Item<'a>>,
    ) -> bool {
        let Some(&entry) = expected.get(*pos) else {
            return false;
        };
        if let Some(draw) = draw {
            let Trace::Draw(expected_index, expected_draw) = entry else {
                return false;
            };
            if expected_index != index || !same_draw(&draw, &expected_draw) {
                return false;
            }
            *pos += 1;
            return true;
        }
        let Trace::GroupOpen(expected_index) = entry else {
            return false;
        };
        if expected_index != index {
            return false;
        }
        *pos += 1;
        let start = items_buf.len();
        self.collect_items_append(&self.tree.nodes[index].children, items_buf);
        let end = items_buf.len();
        let mut matched = true;
        for item_pos in start..end {
            let (_, _, child_index, child_draw) = items_buf[item_pos];
            if !self.match_trace(child_index, child_draw, expected, pos, items_buf) {
                matched = false;
                break;
            }
        }
        items_buf.truncate(start);
        if !matched || !matches!(expected.get(*pos), Some(Trace::GroupClose)) {
            return false;
        }
        *pos += 1;
        true
    }
    fn draw_item(
        &self,
        index: usize,
        draw: Option<Draw<'_>>,
        canvas: &mut [u32],
        spare: &mut Vec<Vec<u32>>,
        items_buf: &mut Vec<Item<'a>>,
        dirty: Option<&mut Vec<[usize; 4]>>,
    ) -> Result<()> {
        let layer = &self.doc.layers[index];
        let mode = match layer.blend {
            12..=15 if self.doc.depth == 16 => 0,
            0..=18 => layer.blend,
            _ => {
                return Err(format!(
                    "aseprite layer {} has blend mode {}, which this reader doesn't know",
                    layer.name, layer.blend
                ));
            }
        };
        if let Some(draw) = draw {
            if self.doc.depth == 8 && self.palette.is_empty() {
                return Err("aseprite indexed sprite is missing its palette chunk".into());
            }
            if let Some(dirty) = dirty
                && let Some(bounds) = self.draw_bounds(draw)
            {
                dirty.push(bounds);
            }
            self.draw(draw, layer, mode, canvas);
        } else {
            let node = &self.tree.nodes[index];
            let bounds = if node.picture || dirty.is_some() {
                self.group_bounds(&node.children)
            } else {
                None
            };
            if let Some(dirty) = dirty
                && let Some(bounds) = bounds
            {
                dirty.push(bounds);
            }
            if !node.picture {
                self.compose(&node.children, canvas, spare, items_buf)?;
            } else if let Some([left, top, right, bottom]) = bounds {
                let mut picture = spare.pop().unwrap_or_default();
                if picture.len() != canvas.len() {
                    picture.resize(canvas.len(), 0);
                }
                let w = self.doc.width;
                for y in top..bottom {
                    let start = y * w + left;
                    picture[start..y * w + right].fill(0);
                }
                self.compose(&node.children, &mut picture, spare, items_buf)?;
                let opacity = layer.opacity as f32 / 255.0;
                for y in top..bottom {
                    let start = y * w + left;
                    let end = y * w + right;
                    lay(&mut canvas[start..end], &picture[start..end], opacity, mode);
                }
                spare.push(picture);
            } else {
                self.compose(&node.children, canvas, spare, items_buf)?;
            }
        }
        Ok(())
    }
    fn compose(
        &self,
        siblings: &[usize],
        canvas: &mut [u32],
        spare: &mut Vec<Vec<u32>>,
        items_buf: &mut Vec<Item<'a>>,
    ) -> Result<()> {
        let start = items_buf.len();
        self.collect_items_append(siblings, items_buf);
        let end = items_buf.len();
        for pos in start..end {
            let (_, _, index, draw) = items_buf[pos];
            self.draw_item(index, draw, canvas, spare, items_buf, None)?;
        }
        items_buf.truncate(start);
        Ok(())
    }
}

fn same_draw(a: &Draw<'_>, b: &Draw<'_>) -> bool {
    std::ptr::eq(a.source, b.source)
        && a.cel.layer == b.cel.layer
        && a.cel.x == b.cel.x
        && a.cel.y == b.cel.y
        && a.cel.opacity == b.cel.opacity
        && a.cel.z == b.cel.z
}

fn restore_dirty(canvas: &mut [u32], base: &[u32], width: usize, dirty: &[[usize; 4]]) {
    let area: usize = dirty.iter().map(|&[l, t, r, b]| (r - l) * (b - t)).sum();
    if area >= canvas.len() / 2 {
        canvas.copy_from_slice(base);
        return;
    }
    for &[left, top, right, bottom] in dirty {
        for y in top..bottom {
            let start = y * width + left;
            let end = y * width + right;
            canvas[start..end].copy_from_slice(&base[start..end]);
        }
    }
}

impl Document<'_> {
    fn source<'b>(&'b self, cel: &'b Cel<'_>) -> Option<&'b Cel<'b>> {
        match cel.linked {
            Some(index) => self.cel_of(index, cel.layer),
            None => Some(cel),
        }
    }
    pub fn compose_frames(&self, mut visit: impl FnMut(usize, &[u32])) -> Result<()> {
        let cells = self.width * self.height;
        if cells
            .checked_mul(self.frames.len())
            .is_none_or(|n| n > 1 << 26)
        {
            return Err("aseprite frames composite to more than 256 MB".into());
        }
        let tree = Tree::new(self);
        let mut budget = 1usize << 26;
        let mut counted = vec![false; self.layers.len()];
        const DRAW_LIMIT: &str = "aseprite cels cover more than 67108864 pixels in total";
        for frame in &self.frames {
            counted.fill(false);
            for cel in &frame.cels {
                if !tree.nodes[cel.layer].shown {
                    continue;
                }
                let Some(source) = self.source(cel) else {
                    continue;
                };
                budget = budget
                    .checked_sub(source.width * source.height)
                    .ok_or(DRAW_LIMIT)?;
                let mut parent = tree.nodes[cel.layer].parent;
                while let Some(i) = parent {
                    if counted[i] {
                        break;
                    }
                    counted[i] = true;
                    if tree.nodes[i].picture {
                        budget = budget.checked_sub(cells).ok_or(DRAW_LIMIT)?
                    }
                    parent = tree.nodes[i].parent;
                }
            }
        }
        let initial_palette = if self.palette_changes.first().is_some_and(|&(at, _)| at > 0) {
            &[]
        } else {
            self.palette.as_slice()
        };
        let mut state = Compositor {
            doc: self,
            palette: initial_palette,
            palette_bg: [0; 256],
            palette_fg: [0; 256],
            tree,
            layers: vec![Vec::new(); self.layers.len()],
            active: vec![false; self.layers.len()],
        };
        if self.depth == 8 {
            state.refresh_palette(initial_palette);
        }
        let mut canvas = vec![0; cells];
        let mut base = Vec::new();
        let mut base_trace: Vec<Trace<'_>> = Vec::new();
        let mut base_root_ends: Vec<usize> = Vec::new();
        let mut prev_trace: Vec<Trace<'_>> = Vec::new();
        let mut cur_trace: Vec<Trace<'_>> = Vec::new();
        let mut prev_root_ends: Vec<usize> = Vec::new();
        let mut cur_root_ends: Vec<usize> = Vec::new();
        let mut items_buf: Vec<Item<'_>> = Vec::new();
        let mut dirty: Vec<[usize; 4]> = Vec::new();
        let mut spare = Vec::new();
        let mut previous: Vec<Draw<'_>> = Vec::new();
        let mut current: Vec<Draw<'_>> = Vec::new();
        let mut cur_items: Vec<Item<'_>> = Vec::new();
        let mut palettes = self.palette_changes.iter().peekable();
        for (i, frame) in self.frames.iter().enumerate() {
            let change = palettes.next_if(|(at, _)| *at == i);
            if let Some((_, colors)) = change {
                state.refresh_palette(colors);
                base_trace.clear();
                base_root_ends.clear();
            }
            current.clear();
            for cel in &frame.cels {
                if !state.tree.nodes[cel.layer].shown {
                    continue;
                }
                let Some(source) = self.source(cel) else {
                    continue;
                };
                current.push(Draw { cel, source });
            }
            let unchanged = i > 0
                && change.is_none()
                && previous.len() == current.len()
                && previous.iter().zip(&current).all(|(a, b)| same_draw(a, b));
            if !unchanged {
                if i > 0 {
                    state.active.fill(false);
                    for layer in &mut state.layers {
                        layer.clear()
                    }
                }
                for &draw in &current {
                    state.layers[draw.cel.layer].push(draw);
                    let mut node = Some(draw.cel.layer);
                    while let Some(n) = node {
                        if state.active[n] {
                            break;
                        }
                        state.active[n] = true;
                        node = state.tree.nodes[n].parent;
                    }
                }
                state.collect_items(&state.tree.roots, &mut cur_items);
                let base_root_len = base_root_ends.len();
                let mut base_pos = 0;
                let reuse_base = base_root_len > 0
                    && cur_items.len() >= base_root_len
                    && cur_items[..base_root_len].iter().all(|&(_, _, idx, draw)| {
                        state.match_trace(idx, draw, &base_trace, &mut base_pos, &mut items_buf)
                    })
                    && base_pos == base_trace.len();
                cur_trace.clear();
                cur_root_ends.clear();
                if reuse_base {
                    restore_dirty(&mut canvas, &base, self.width, &dirty);
                    dirty.clear();
                    for &(_, _, index, draw) in &cur_items[base_root_len..] {
                        state.draw_item(
                            index,
                            draw,
                            &mut canvas,
                            &mut spare,
                            &mut items_buf,
                            Some(&mut dirty),
                        )?;
                    }
                    cur_trace.extend_from_slice(&base_trace);
                    cur_root_ends.extend_from_slice(&base_root_ends);
                    for &(_, _, index, draw) in &cur_items[base_root_len..] {
                        state.append_trace(index, draw, &mut cur_trace, &mut items_buf);
                        cur_root_ends.push(cur_trace.len());
                    }
                } else {
                    if i > 0 {
                        canvas.fill(0);
                    }
                    dirty.clear();
                    base_trace.clear();
                    base_root_ends.clear();
                    let mut prev_pos = 0;
                    let mut shared = 0;
                    for (k, &(_, _, index, draw)) in cur_items.iter().enumerate() {
                        let Some(&end) = prev_root_ends.get(k) else {
                            break;
                        };
                        if state.match_trace(
                            index,
                            draw,
                            &prev_trace[..end],
                            &mut prev_pos,
                            &mut items_buf,
                        ) && prev_pos == end
                        {
                            shared = k + 1;
                        } else {
                            break;
                        }
                    }
                    for &(_, _, index, draw) in &cur_items {
                        state.append_trace(index, draw, &mut cur_trace, &mut items_buf);
                        cur_root_ends.push(cur_trace.len());
                    }
                    if shared > 0 {
                        for &(_, _, index, draw) in &cur_items[..shared] {
                            state.draw_item(
                                index,
                                draw,
                                &mut canvas,
                                &mut spare,
                                &mut items_buf,
                                None,
                            )?;
                        }
                        if base.len() != cells {
                            base.resize(cells, 0);
                        }
                        base.copy_from_slice(&canvas);
                        let prefix_end = cur_root_ends[shared - 1];
                        base_trace.extend_from_slice(&cur_trace[..prefix_end]);
                        base_root_ends.extend_from_slice(&cur_root_ends[..shared]);
                        for &(_, _, index, draw) in &cur_items[shared..] {
                            state.draw_item(
                                index,
                                draw,
                                &mut canvas,
                                &mut spare,
                                &mut items_buf,
                                Some(&mut dirty),
                            )?;
                        }
                    } else {
                        for &(_, _, index, draw) in &cur_items {
                            state.draw_item(
                                index,
                                draw,
                                &mut canvas,
                                &mut spare,
                                &mut items_buf,
                                None,
                            )?;
                        }
                    }
                }
                std::mem::swap(&mut previous, &mut current);
                std::mem::swap(&mut prev_trace, &mut cur_trace);
                std::mem::swap(&mut prev_root_ends, &mut cur_root_ends);
            }
            visit(i, &canvas);
        }
        Ok(())
    }
}
