use super::theme::Rgba;
use crate::layout::page::PageLayout;
use crate::layout::tree::Kind;
use crate::model::{Frame, Value};
use crate::session::{EvaluatedProperty, Session};
use crate::values::{Error, Result, Values};

const ON_TAP: u16 = 35;
const DISABLED: u16 = 58;
const PRESS_COLOR: u16 = 59;
const ROLE: u16 = 69;
const PRESS_SCALE: u16 = 81;
const HOVER_COLOR: u16 = 115;
const PRESS_OPACITY: u16 = 116;
const RIPPLE: u16 = 288;
const PLAIN_PRESS_OPACITY: f64 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub is_hovered: bool,
    pub is_pressed: bool,
    pub marks_buttons: bool,
    pub marks_hovered_buttons: bool,
    pub stands_still: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateLook {
    pub fill: Option<Rgba>,
    pub fade: f64,
    pub scale: f64,
    pub opacity: f64,
}

impl StateLook {
    pub const NONE: Self = Self { fill: None, fade: 0.0, scale: 1.0, opacity: 1.0 };
}

fn answers_presses(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Toggle | Kind::Slider | Kind::StepSlider | Kind::Segments | Kind::Chart | Kind::ChartPreview | Kind::ChartLegend
    )
}

fn last(props: &[EvaluatedProperty], key: u16) -> Option<Value> {
    props.iter().rev().find(|p| p.key == key && p.action.is_none()).map(|p| p.value).filter(|value| *value != Value::Null)
}

fn number(values: Values<'_>, props: &[EvaluatedProperty], key: u16, plain: f64) -> f64 {
    last(props, key).and_then(|value| values.double(value)).filter(|n| n.is_finite()).unwrap_or(plain)
}

fn is_button(kind: Kind, values: Values<'_>, props: &[EvaluatedProperty]) -> Result<bool> {
    Ok(kind == Kind::Button
        || props.iter().any(|p| p.key == ON_TAP && p.action.is_some())
            && matches!(last(props, ROLE), Some(Value::String(role)) if values.string(role)? == "button"))
}

impl PageLayout {
    pub fn state_look(&self, session: &Session<'_>, instance: u32, touch: Touch) -> Result<StateLook> {
        let item = session.instances().get(instance as usize).ok_or(Error::InvalidReference)?;
        let element = self.element(instance as usize).ok_or(Error::InvalidReference)?;
        let props = item.properties.slice(session.properties()).ok_or(Error::InvalidReference)?;
        let values = session.values();
        let kind = self.layout.tree.n(element).kind;
        let is_disabled = last(props, DISABLED).is_some_and(|value| values.truth(value) == Ok(true));
        let color = |key| match last(props, key) {
            Some(Value::String(name)) => values.string(name).map(|name| (!name.is_empty()).then(|| self.theme.resolve_color(name))),
            _ => Ok(None),
        };
        let (press, hover) = (color(PRESS_COLOR)?, color(HOVER_COLOR)?);
        let is_marked = touch.marks_buttons && !is_disabled && is_button(kind, values, props)?;
        let marks_hover = is_marked && touch.marks_hovered_buttons;
        let highlight = || self.theme.token("highlight");
        let is_pressed = touch.is_pressed && answers_presses(kind);
        let mut look = StateLook {
            fade: self.effects.get(&element).and_then(|fx| fx.motions.as_ref()).map_or(0.0, |motions| motions.duration),
            ..StateLook::NONE
        };
        if let Some(press) = press.filter(|_| is_pressed) {
            look.fill = Some(press.unwrap_or_else(highlight));
        } else if touch.is_hovered && !is_disabled {
            look.fill = hover.unwrap_or_else(|| (marks_hover && press.is_none()).then(highlight));
        }
        if !is_pressed || touch.stands_still {
            return Ok(look);
        }
        look.scale = number(values, props, PRESS_SCALE, 1.0);
        let recolors = press.is_some() || hover.is_some() || marks_hover;
        let dimmed = number(values, props, PRESS_OPACITY, PLAIN_PRESS_OPACITY);
        if look.scale == 1.0 && !recolors && !is_marked && last(props, RIPPLE).is_none() && dimmed < 1.0 {
            look.opacity = if self.owns_layer(element) { dimmed.max(0.0) } else { PLAIN_PRESS_OPACITY };
        }
        Ok(look)
    }

    pub fn ripple_color(&self, session: &Session<'_>, instance: u32, marks_buttons: bool) -> Result<Option<Rgba>> {
        let item = session.instances().get(instance as usize).ok_or(Error::InvalidReference)?;
        let element = self.element(instance as usize).ok_or(Error::InvalidReference)?;
        let props = item.properties.slice(session.properties()).ok_or(Error::InvalidReference)?;
        let values = session.values();
        let kind = self.layout.tree.n(element).kind;
        if kind == Kind::Toggle || last(props, DISABLED).is_some_and(|value| values.truth(value) == Ok(true)) {
            return Ok(None);
        }
        if let Some(Value::String(name)) = last(props, RIPPLE)
            && let name = values.string(name)?
            && !name.is_empty()
        {
            return Ok(self.theme.resolve_color(name));
        }
        Ok((marks_buttons && is_button(kind, values, props)?).then(|| self.theme.token("track")))
    }

    pub fn state_box(&self, element: u32) -> (Frame, [f64; 4], bool) {
        let kind = self.layout.tree.n(element).kind;
        let frame = self.frame_in_page(element);
        let effects = self.effects.get(&element).cloned().unwrap_or_default();
        let shown = self.model(element, kind, self.paint(element), &effects, frame);
        (frame, shown.radii, shown.smooth_corners)
    }

    pub fn press_pivot(&self, element: u32) -> [f64; 2] {
        let frame = self.frame_in_page(element);
        let anchor = self.traits(element, self.layout.tree.n(element).kind).anchor;
        [frame.x + frame.width * anchor[0], frame.y + frame.height * anchor[1]]
    }
}
