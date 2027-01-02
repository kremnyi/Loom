use std::rc::Rc;

use crate::attributes::{Attributes, Name};
use crate::build::Builder;
use crate::color::color;
use crate::markers::Markers;
use crate::text;
use crate::transform::LENGTH_UNITS;
use crate::vector::Paint as VectorPaint;

#[derive(Clone)]
pub(crate) enum Paint {
    None,
    Color(u32),
    Current,
    Url(Rc<str>, VectorPaint),
    Context(VectorPaint),
}

impl Paint {
    pub fn painted(&self, color: Option<u32>) -> Self {
        let current = color.map_or(VectorPaint::Current, VectorPaint::Color);
        match self {
            Self::Current => Self::Context(current),
            Self::Url(id, VectorPaint::Current) => Self::Url(id.clone(), current),
            _ => self.clone(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Style {
    pub opacity: f32,
    pub fill: Paint,
    pub fill_opacity: f32,
    pub even_odd: bool,
    pub stroke: Paint,
    pub stroke_opacity: f32,
    pub stroke_width: f32,
    pub cap: u8,
    pub join: u8,
    pub miter: f32,
    pub stroke_first: bool,
    pub marker_index: usize,
    pub markers: Markers,
    pub dash: Rc<[f32]>,
    pub dash_offset: f32,
    pub color: Option<u32>,
    pub visible: bool,
    pub clip_even_odd: bool,
    pub font_size: f64,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            fill: Paint::Color(0x0000_00ff),
            fill_opacity: 1.0,
            even_odd: false,
            stroke: Paint::None,
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            cap: 0,
            join: 0,
            miter: 4.0,
            stroke_first: false,
            marker_index: 2,
            markers: Markers::default(),
            dash: Rc::new([]),
            dash_offset: 0.0,
            color: None,
            visible: true,
            clip_even_odd: false,
            font_size: 16.0,
        }
    }
}

pub(crate) fn keyword(raw: &str) -> String {
    text::lowercased(text::trimmed(raw))
}

pub(crate) fn is_inherit(raw: &str) -> bool {
    raw.len() >= 7 && !raw.starts_with('#') && text::trimmed(raw).eq_ignore_ascii_case("inherit")
}

#[inline]
fn eq_keyword(trimmed: &str, expected: &str) -> bool {
    if trimmed.is_ascii() {
        trimmed.eq_ignore_ascii_case(expected)
    } else {
        text::lowercased(trimmed) == expected
    }
}

#[inline]
fn is_percent_suffix(s: &str) -> bool {
    if s.is_ascii() {
        s.ends_with('%')
    } else {
        text::ends_with(s, "%")
    }
}

#[inline]
fn is_dash_separator(c: char) -> bool {
    matches!(c, ',' | ' ' | '\t' | '\n' | '\r')
}

#[inline]
fn unit_scale(unit: &str, scale: f64, font_size: f64, root_font_size: f64) -> f64 {
    match unit {
        "em" => font_size,
        "ex" => font_size * 0.5,
        "rem" => root_font_size,
        _ => scale,
    }
}

fn absolute_length_trimmed(v: &str, font_size: f64, root_font_size: f64) -> Option<f64> {
    if v.is_ascii() {
        let bytes = v.as_bytes();
        let Some(&last) = bytes.last() else {
            return text::finite(v);
        };
        if last == b'%' {
            return None;
        }
        if last.is_ascii_alphabetic() {
            let tail = last | 0x20;
            let matched = match tail {
                b'x' => {
                    if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'p' {
                        Some(("px", 1.0))
                    } else if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'e' {
                        Some(("ex", 8.0))
                    } else {
                        None
                    }
                }
                b't' if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'p' => {
                    Some(("pt", 4.0 / 3.0))
                }
                b'c' if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'p' => {
                    Some(("pc", 16.0))
                }
                b'q' => Some(("q", 96.0 / 101.6)),
                b'm' => {
                    if bytes.len() >= 3
                        && bytes[bytes.len() - 3] | 0x20 == b'r'
                        && bytes[bytes.len() - 2] | 0x20 == b'e'
                    {
                        Some(("rem", 16.0))
                    } else if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'e' {
                        Some(("em", 16.0))
                    } else if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'm' {
                        Some(("mm", 96.0 / 25.4))
                    } else if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'c' {
                        Some(("cm", 96.0 / 2.54))
                    } else {
                        None
                    }
                }
                b'n' if bytes.len() >= 2 && bytes[bytes.len() - 2] | 0x20 == b'i' => {
                    Some(("in", 96.0))
                }
                _ => None,
            };
            if let Some((unit, scale)) = matched {
                let n = text::finite(&v[..v.len() - unit.len()])?;
                return Some(n * unit_scale(unit, scale, font_size, root_font_size));
            }
        }
        return text::finite(v);
    }
    let lower = text::lowercased(v);
    if text::ends_with(&lower, "%") {
        return None;
    }
    for (unit, scale) in LENGTH_UNITS {
        if !text::ends_with(&lower, unit) {
            continue;
        }
        let n = text::finite(&lower[..lower.len() - unit.len()])?;
        return Some(n * unit_scale(unit, scale, font_size, root_font_size));
    }
    text::finite(&lower)
}

pub(crate) fn absolute_length(raw: &str, font_size: f64, root_font_size: f64) -> Option<f64> {
    if let Some(number) = text::plain_number(raw) {
        return Some(number);
    }
    absolute_length_trimmed(text::trimmed(raw), font_size, root_font_size)
}

pub(crate) fn resolve_font_size(raw: &str, parent: f64, root: f64) -> Option<f64> {
    let v = text::trimmed(raw);
    if eq_keyword(v, "inherit") {
        return Some(parent);
    }
    if v.is_ascii() {
        if let Some(rest) = v.strip_suffix('%') {
            let n = text::finite(text::trimmed(rest)).filter(|&n| n >= 0.0)?;
            return Some(n / 100.0 * parent);
        }
        return absolute_length_trimmed(v, parent, root).filter(|&size| size >= 0.0);
    }
    let lower = text::lowercased(v);
    if text::ends_with(&lower, "%") {
        let n = text::finite(text::trimmed(&lower[..lower.len() - 1])).filter(|&n| n >= 0.0)?;
        return Some(n / 100.0 * parent);
    }
    absolute_length_trimmed(&lower, parent, root).filter(|&size| size >= 0.0)
}

pub(crate) fn fraction(raw: &str) -> Option<f32> {
    let clamp = |v: f64| crate::geometry::max(0.0, crate::geometry::min(1.0, v)) as f32;
    if !raw.ends_with('.')
        && let Some(number) = text::plain_number(raw)
    {
        return Some(clamp(number));
    }
    let decimal = |s: &str| {
        if s.contains(['x', 'X']) {
            return None;
        }
        if let Some(dot) = s.find('.')
            && !s.as_bytes().get(dot + 1).is_some_and(u8::is_ascii_digit)
        {
            return None;
        }
        s.parse::<f64>().ok().filter(|n| n.is_finite())
    };
    let v = text::trimmed(raw);
    if is_percent_suffix(v) {
        return decimal(&v[..v.len() - 1]).map(|n| clamp(n / 100.0));
    }
    decimal(v).map(clamp)
}

fn has_empty_comma_component(raw: &str) -> bool {
    let mut comma = false;
    let mut value = false;
    if raw.is_ascii() {
        for &byte in raw.as_bytes() {
            if byte == b',' {
                if !value {
                    return true;
                }
                (value, comma) = (false, true);
            } else if !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c) {
                value = true;
            }
        }
        return comma && !value;
    }
    for (_, character) in text::clusters(raw) {
        if character == "," {
            if !value {
                return true;
            }
            (value, comma) = (false, true);
        } else if !matches!(character, " " | "\t" | "\n" | "\r" | "\r\n" | "\u{c}") {
            value = true;
        }
    }
    comma && !value
}

pub(crate) fn fill_rule(raw: &str) -> Option<bool> {
    let v = text::trimmed(raw);
    if v.is_ascii() {
        if v.eq_ignore_ascii_case("nonzero") || v.eq_ignore_ascii_case("initial") {
            Some(false)
        } else if v.eq_ignore_ascii_case("evenodd") {
            Some(true)
        } else {
            None
        }
    } else {
        match text::lowercased(v).as_str() {
            "nonzero" | "initial" => Some(false),
            "evenodd" => Some(true),
            _ => None,
        }
    }
}

pub(crate) fn stroke_length(raw: &str) -> Option<f64> {
    match text::trimmed(raw).strip_suffix('%') {
        Some(number) => text::finite(number),
        None => absolute_length(raw, 16.0, 16.0),
    }
}

fn dash_tokens(raw: &str) -> Vec<&str> {
    text::split(raw, |c| {
        matches!(c, "," | " " | "\t" | "\n" | "\r" | "\r\n")
    })
}

pub(crate) fn is_dash_array(raw: &str) -> bool {
    if eq_keyword(text::trimmed(raw), "none") {
        return true;
    }
    if has_empty_comma_component(raw) {
        return false;
    }
    if raw.is_ascii() {
        let mut any = false;
        for token in raw.split(is_dash_separator).filter(|t| !t.is_empty()) {
            if !stroke_length(token).is_some_and(|length| length >= 0.0) {
                return false;
            }
            any = true;
        }
        return any;
    }
    let tokens = dash_tokens(raw);
    !tokens.is_empty()
        && tokens
            .iter()
            .all(|token| stroke_length(token).is_some_and(|length| length >= 0.0))
}

pub(crate) fn paint_order(raw: &str) -> Option<(bool, usize)> {
    if raw.is_ascii() {
        let mut order = [""; 3];
        let mut count = 0;
        for token in raw
            .split(|c: char| matches!(c, ' ' | '\t'..='\r'))
            .filter(|t| !t.is_empty())
        {
            if count == 3 {
                return None;
            }
            order[count] = token;
            count += 1;
        }
        if count == 1
            && (order[0].eq_ignore_ascii_case("normal") || order[0].eq_ignore_ascii_case("initial"))
        {
            return Some((false, 2));
        }
        if count == 0 {
            return None;
        }
        let mut first = None;
        let mut markers = 2;
        for i in 0..count {
            let token = order[i];
            let kind = if token.eq_ignore_ascii_case("fill") {
                0
            } else if token.eq_ignore_ascii_case("stroke") {
                1
            } else if token.eq_ignore_ascii_case("markers") {
                2
            } else {
                return None;
            };
            if order[..i].iter().any(|prev| prev.eq_ignore_ascii_case(token)) {
                return None;
            }
            if kind < 2 && first.is_none() {
                first = Some(kind == 1);
            } else if kind == 2 {
                markers = i;
            }
        }
        return Some((first.unwrap_or(false), markers));
    }
    let lower = text::lowercased(raw);
    let order = text::words(&lower);
    if order == ["normal"] || order == ["initial"] {
        return Some((false, 2));
    }
    let valid = !order.is_empty()
        && order.len() <= 3
        && order
            .iter()
            .enumerate()
            .all(|(i, o)| matches!(*o, "fill" | "stroke" | "markers") && !order[..i].contains(o));
    valid.then(|| {
        let first = order.iter().find(|o| matches!(**o, "fill" | "stroke"));
        let markers = order.iter().position(|o| *o == "markers");
        (first == Some(&"stroke"), markers.unwrap_or(2))
    })
}

impl<'a> Builder<'a> {
    pub fn inherit(&mut self, parent: &Style, p: &Attributes, root: bool) -> Style {
        let mut s = parent.clone();
        // Unlike fill-opacity and stroke-opacity, opacity is not inherited by default.
        s.opacity = match p.get(Name::Opacity) {
            Some(raw) if is_inherit(raw) => parent.opacity,
            authored => authored.and_then(fraction).unwrap_or(1.0),
        };
        let saved = self.font_size;
        if let Some(size) = p.get(Name::FontSize).and_then(|v| {
            resolve_font_size(
                v,
                parent.font_size,
                if root { 16.0 } else { self.root_font_size },
            )
        }) {
            s.font_size = size;
        }
        self.font_size = s.font_size;
        if p.get(Name::Color).is_some_and(|v| eq_keyword(text::trimmed(v), "initial")) {
            s.color = None;
        } else if let Some(color) = p
            .get(Name::Color)
            .filter(|v| !is_inherit(v))
            .and_then(|v| color(v, parent.color))
        {
            s.color = Some(color);
        }
        if let Some(raw) = p.get(Name::Fill) {
            let value = text::trimmed(raw);
            if eq_keyword(value, "initial") {
                s.fill = Style::default().fill;
            } else if !eq_keyword(value, "inherit")
                && !eq_keyword(value, "unset")
                && let Some(fill) = self.paint(raw, s.color)
            {
                s.fill = fill;
            }
        }
        let initial = |v: &str| text::trimmed(v).eq_ignore_ascii_case("initial");
        let paint_opacity = |v: &str| fraction(v).or_else(|| initial(v).then_some(1.0));
        if let Some(f) = p.get(Name::FillOpacity).and_then(paint_opacity) {
            s.fill_opacity = f;
        }
        if let Some(rule) = p.get(Name::FillRule).and_then(fill_rule) {
            s.even_odd = rule;
        }
        if let Some(rule) = p.get(Name::ClipRule).and_then(fill_rule) {
            s.clip_even_odd = rule;
        }
        if let Some(raw) = p.get(Name::Stroke) {
            let value = text::trimmed(raw);
            if eq_keyword(value, "initial") {
                s.stroke = Style::default().stroke;
            } else if !eq_keyword(value, "inherit")
                && !eq_keyword(value, "unset")
                && let Some(stroke) = self.paint(raw, s.color)
            {
                s.stroke = stroke;
            }
        }
        if let Some(f) = p.get(Name::StrokeOpacity).and_then(paint_opacity) {
            s.stroke_opacity = f;
        }
        if let Some(f) = p
            .get(Name::StrokeWidth)
            .and_then(|v| self.length(v, 2).or_else(|| initial(v).then_some(1.0)))
        {
            if f >= 0.0 {
                s.stroke_width = f as f32;
            } else {
                self.warn("a negative stroke-width is ignored");
            }
        }
        if let Some(order) = p.get(Name::PaintOrder).and_then(paint_order) {
            (s.stroke_first, s.marker_index) = order;
        }
        if let Some(v) = p.get(Name::StrokeLinecap) {
            let v = text::trimmed(v);
            if v.is_ascii() {
                if v.eq_ignore_ascii_case("butt") || v.eq_ignore_ascii_case("initial") {
                    s.cap = 0;
                } else if v.eq_ignore_ascii_case("round") {
                    s.cap = 1;
                } else if v.eq_ignore_ascii_case("square") {
                    s.cap = 2;
                }
            } else {
                match text::lowercased(v).as_str() {
                    "butt" | "initial" => s.cap = 0,
                    "round" => s.cap = 1,
                    "square" => s.cap = 2,
                    _ => {}
                }
            }
        }
        if let Some(v) = p.get(Name::StrokeLinejoin) {
            let v = text::trimmed(v);
            if v.is_ascii() {
                if v.eq_ignore_ascii_case("miter")
                    || v.eq_ignore_ascii_case("miter-clip")
                    || v.eq_ignore_ascii_case("arcs")
                    || v.eq_ignore_ascii_case("initial")
                {
                    s.join = 0;
                } else if v.eq_ignore_ascii_case("round") {
                    s.join = 1;
                } else if v.eq_ignore_ascii_case("bevel") {
                    s.join = 2;
                }
            } else {
                match text::lowercased(v).as_str() {
                    "miter" | "miter-clip" | "arcs" | "initial" => s.join = 0,
                    "round" => s.join = 1,
                    "bevel" => s.join = 2,
                    _ => {}
                }
            }
        }
        if let Some(f) = p
            .get(Name::StrokeMiterlimit)
            .and_then(|v| text::double(text::trimmed(v)).or_else(|| initial(v).then_some(4.0)))
            && f.is_finite()
            && f >= 1.0
        {
            s.miter = f.min(9999.0) as f32;
        }
        if let Some(v) = p.get(Name::StrokeDasharray).filter(|v| !is_inherit(v)) {
            self.dashes(v, &mut s);
        }
        if let Some(f) = p
            .get(Name::StrokeDashoffset)
            .and_then(|v| self.length(v, 2).or_else(|| initial(v).then_some(0.0)))
        {
            s.dash_offset = f as f32;
        }
        if let Some(v) = p.get(Name::Visibility) {
            let v = text::trimmed(v);
            if v.is_ascii() {
                if v.eq_ignore_ascii_case("visible") || v.eq_ignore_ascii_case("initial") {
                    s.visible = true;
                } else if v.eq_ignore_ascii_case("hidden") || v.eq_ignore_ascii_case("collapse") {
                    s.visible = false;
                }
            } else {
                match text::lowercased(v).as_str() {
                    "visible" | "initial" => s.visible = true,
                    "hidden" | "collapse" => s.visible = false,
                    _ => {}
                }
            }
        }
        let shorthand = p.get(Name::Marker);
        for (name, slot) in [
            (Name::MarkerStart, &mut s.markers.start),
            (Name::MarkerMid, &mut s.markers.mid),
            (Name::MarkerEnd, &mut s.markers.end),
        ] {
            if let Some(value) = p.get(name).or(shorthand).filter(|v| !is_inherit(v)) {
                *slot = self.reference(Some(value), "marker");
            }
        }
        self.font_size = saved;
        s
    }

    fn dashes(&mut self, v: &str, s: &mut Style) {
        let trimmed = text::trimmed(v);
        if eq_keyword(trimmed, "none") || eq_keyword(trimmed, "initial") {
            s.dash = Rc::new([]);
            return;
        }
        if has_empty_comma_component(v) {
            return;
        }
        const STACK: usize = 16;
        let mut stack = [0.0f32; STACK];
        let mut stack_len = 0usize;
        let mut heap: Vec<f32> = Vec::new();
        let mut on_heap = false;
        let mut nonzero = false;
        let mut push_dash = |length: f64| {
            nonzero |= length != 0.0;
            let value = length as f32;
            if !on_heap && stack_len < STACK {
                stack[stack_len] = value;
                stack_len += 1;
            } else {
                if !on_heap {
                    heap.extend_from_slice(&stack[..stack_len]);
                    on_heap = true;
                }
                heap.push(value);
            }
        };
        if v.is_ascii() {
            for token in v.split(is_dash_separator).filter(|t| !t.is_empty()) {
                let Some(length) = self.length(token, 2).filter(|&l| l >= 0.0) else {
                    return;
                };
                push_dash(length);
            }
        } else {
            for token in dash_tokens(v) {
                let Some(length) = self.length(token, 2).filter(|&l| l >= 0.0) else {
                    return;
                };
                push_dash(length);
            }
        }
        let len = if on_heap { heap.len() } else { stack_len };
        if len == 0 {
            return;
        }
        if !nonzero {
            s.dash = Rc::new([]);
            return;
        }
        let most = self.limits.max_dash;
        if !on_heap && len * if len % 2 == 1 { 2 } else { 1 } <= STACK && len <= most {
            let mut total = len;
            if len % 2 == 1 {
                for i in 0..len {
                    stack[len + i] = stack[i];
                }
                total = len * 2;
            }
            if total > most {
                self.warn(format!("stroke-dasharray longer than {most} is cut"));
                total = most - most % 2;
            }
            s.dash = Rc::from(&stack[..total]);
            return;
        }
        if !on_heap {
            heap.extend_from_slice(&stack[..stack_len]);
        }
        if heap.len() % 2 == 1 {
            heap.extend_from_within(..);
        }
        if heap.len() > most {
            self.warn(format!("stroke-dasharray longer than {most} is cut"));
            heap.truncate(most - most % 2);
        }
        s.dash = heap.into();
    }

    pub fn inherited_style(&mut self, e: usize) -> Style {
        let parent = self.tree[e].parent;
        let inherited = match parent {
            Some(parent) => self.inherited_style(parent),
            None => Style::default(),
        };
        let p = self.props(e);
        self.inherit(&inherited, &p, parent.is_none())
    }

    pub fn paint(&mut self, raw: &str, current: Option<u32>) -> Option<Paint> {
        let v = text::trimmed(raw);
        if v.starts_with('#')
            && let Some(color) = color(v, current)
        {
            return Some(Paint::Color(color));
        }
        let is_ascii = v.is_ascii();
        let is_context_fill = if is_ascii {
            v.eq_ignore_ascii_case("context-fill")
        } else {
            text::lowercased(v) == "context-fill"
        };
        let is_context_stroke = !is_context_fill
            && if is_ascii {
                v.eq_ignore_ascii_case("context-stroke")
            } else {
                text::lowercased(v) == "context-stroke"
            };
        if let Some(context) = &self.context_paints
            && (is_context_fill || is_context_stroke)
        {
            let paint = if is_context_fill {
                context.0.clone()
            } else {
                context.1.clone()
            };
            return Some(match paint {
                Paint::Context(VectorPaint::Gradient(_)) => {
                    self.warn("gradient context paint on markers is ignored");
                    Paint::None
                }
                Paint::Url(id, fallback) => {
                    let server = self.ids.get(id.as_ref()).is_some_and(|&t| {
                        let name = self.tree[t].name.as_ref();
                        name == "pattern" || text::ends_with(name, "Gradient")
                    });
                    if server {
                        self.warn("a gradient or pattern as context paint is ignored");
                        Paint::None
                    } else {
                        Paint::Context(fallback)
                    }
                }
                paint => paint,
            });
        }
        if is_context_fill || is_context_stroke || eq_keyword(v, "none") {
            return Some(Paint::None);
        }
        if eq_keyword(v, "currentcolor") {
            return Some(Paint::Current);
        }
        let unknown = || format!("unknown paint {}", text::prefix(v, 32));
        let is_url = if is_ascii {
            v.len() >= 4 && v.as_bytes()[..4].eq_ignore_ascii_case(b"url(")
        } else {
            text::starts_with(&text::lowercased(v), "url(")
        };
        if is_url {
            let open = if v.len() >= 4 && v.as_bytes()[..4].is_ascii() {
                4
            } else {
                text::offset(v, 4)
            };
            let Some(close) = crate::clips::url_close(v, open) else {
                return Some(Paint::None);
            };
            let mut reference = text::trimmed(v.get(open..close).unwrap_or(""));
            if reference.is_ascii() {
                if let Some(&quote @ (b'"' | b'\'')) = reference.as_bytes().first() {
                    if reference.len() < 2 || reference.as_bytes().last() != Some(&quote) {
                        return None;
                    }
                    reference = &reference[1..reference.len() - 1];
                }
            } else if let Some((_, quote @ ("\"" | "'"))) = text::clusters(reference).next() {
                if text::count(reference) < 2 || !text::ends_with(reference, quote) {
                    return None;
                }
                reference = text::drop_ends(reference);
            }
            let spare = text::trimmed(&v[close + 1..]);
            let spare_none = spare.is_empty() || eq_keyword(spare, "none");
            let fallback = if spare_none {
                VectorPaint::None
            } else if eq_keyword(spare, "currentcolor") {
                VectorPaint::Current
            } else {
                color(spare, current).map_or(VectorPaint::None, VectorPaint::Color)
            };
            if fallback.is_none() && !spare_none {
                self.warn(unknown());
                return None;
            }
            let target = if reference.is_ascii() {
                reference.strip_prefix('#')
            } else {
                text::starts_with(reference, "#").then(|| text::drop_first(reference, 1))
            };
            let Some(target) = target else {
                self.warn("external references are ignored");
                return Some(match fallback {
                    VectorPaint::Color(color) => Paint::Color(color),
                    VectorPaint::Current => Paint::Current,
                    _ => Paint::None,
                });
            };
            return Some(Paint::Url(target.into(), fallback));
        }
        let is_var = if is_ascii {
            v.len() >= 4 && v.as_bytes()[..4].eq_ignore_ascii_case(b"var(")
        } else {
            text::starts_with(&text::lowercased(v), "var(")
        };
        if is_var {
            self.warn("CSS variables are not supported");
            return Some(Paint::None);
        }
        if let Some(color) = color(v, current) {
            return Some(Paint::Color(color));
        }
        self.warn(unknown());
        None
    }

    pub fn length(&self, raw: &str, axis: usize) -> Option<f64> {
        if let Some(number) = text::plain_number(raw) {
            return Some(number);
        }
        let v = text::trimmed(raw);
        if is_percent_suffix(v) {
            let n = text::finite(&v[..v.len() - 1])?;
            let (w, h) = self.viewport;
            let base = match axis {
                0 => w,
                1 => h,
                _ => ((w * w + h * h) / 2.0).sqrt(),
            };
            return Some(n / 100.0 * base);
        }
        absolute_length_trimmed(v, self.font_size, self.root_font_size)
    }
}
