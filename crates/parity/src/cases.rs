//! Astryx web props to gpui-astryx builders. Each component maps the web
//! props it supports; any other prop is an error, so a case can never pass
//! by silently dropping what Astryx draws.

use std::collections::BTreeSet;

use gpui_astryx::{
    AnyElement, Axis, Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardVariant,
    Checkbox, ControlSize, Divider, DividerVariant, ElementId, Elevation, Heading,
    IntoElement as _, ParentElement as _, ProgressBar, ProgressBarVariant, RadioList,
    RadioListItem, Styled as _, Switch, Text, TextColor, TextRole, px,
};
use serde_json::{Map, Value};

use crate::format::Case;

/// Builds the GPUI element for one case.
pub(crate) fn build(component: &str, case: &Case, id: ElementId) -> Result<AnyElement, String> {
    node(component, &case.props, case.children.as_ref(), id)
}

/// One component and its children, as in `React.createElement`.
fn node(
    component: &str,
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let mut props = Props::new(props);
    let mut children = Children {
        value: children,
        used: false,
    };
    let element = match component {
        "Button" => button(&mut props, id)?,
        "Badge" => badge(&mut props)?,
        "Card" => card(&mut props, children.elements(&id)?)?,
        "Text" => text(&mut props, children.text()?)?,
        "Heading" => heading(&mut props, children.text()?)?,
        "Switch" => switch(&mut props, id)?,
        "CheckboxInput" => checkbox(&mut props, id)?,
        "Divider" => divider(&mut props)?,
        "RadioList" => radio_list(&mut props, &mut children, id)?,
        "ProgressBar" => progress_bar(&mut props, id)?,
        _ => {
            return Err(format!(
                "no GPUI mapping for component `{component}` in crates/parity/src/cases.rs"
            ));
        }
    };
    if children.value.is_some() && !children.used {
        return Err(format!("{component} does not take children"));
    }
    props.finish(component)?;
    Ok(element)
}

fn button(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let variant = match props.str("variant")?.unwrap_or("secondary") {
        "primary" => ButtonVariant::Primary,
        "secondary" => ButtonVariant::Secondary,
        "ghost" => ButtonVariant::Ghost,
        "destructive" => ButtonVariant::Destructive,
        other => return Err(format!("Button variant `{other}` has no GPUI equivalent")),
    };
    let size = match props.str("size")?.unwrap_or("md") {
        "sm" => ButtonSize::Sm,
        "md" => ButtonSize::Md,
        "lg" => ButtonSize::Lg,
        other => return Err(format!("Button size `{other}` has no GPUI equivalent")),
    };
    Ok(Button::new(id, props.required_str("label")?.to_owned())
        .variant(variant)
        .size(size)
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .into_any_element())
}

fn badge(props: &mut Props<'_>) -> Result<AnyElement, String> {
    let variant = match props.str("variant")?.unwrap_or("neutral") {
        "neutral" => BadgeVariant::Neutral,
        "info" => BadgeVariant::Info,
        "success" => BadgeVariant::Success,
        "warning" => BadgeVariant::Warning,
        "error" => BadgeVariant::Error,
        "blue" => BadgeVariant::Blue,
        "cyan" => BadgeVariant::Cyan,
        "green" => BadgeVariant::Green,
        "orange" => BadgeVariant::Orange,
        "pink" => BadgeVariant::Pink,
        "purple" => BadgeVariant::Purple,
        "red" => BadgeVariant::Red,
        "teal" => BadgeVariant::Teal,
        "yellow" => BadgeVariant::Yellow,
        other => return Err(format!("Badge variant `{other}` has no GPUI equivalent")),
    };
    Ok(Badge::new(props.required_str("label")?.to_owned())
        .variant(variant)
        .into_any_element())
}

fn card(props: &mut Props<'_>, children: Vec<AnyElement>) -> Result<AnyElement, String> {
    let variant = match props.str("variant")?.unwrap_or("default") {
        "default" => CardVariant::Default,
        "transparent" => CardVariant::Transparent,
        "muted" => CardVariant::Muted,
        "blue" => CardVariant::Blue,
        "cyan" => CardVariant::Cyan,
        "gray" => CardVariant::Gray,
        "green" => CardVariant::Green,
        "orange" => CardVariant::Orange,
        "pink" => CardVariant::Pink,
        "purple" => CardVariant::Purple,
        "red" => CardVariant::Red,
        "teal" => CardVariant::Teal,
        "yellow" => CardVariant::Yellow,
        other => return Err(format!("Card variant `{other}` has no GPUI equivalent")),
    };
    let elevation = match props.str("elevation")?.unwrap_or("none") {
        "none" => Elevation::None,
        "low" => Elevation::Low,
        "med" => Elevation::Med,
        "high" => Elevation::High,
        other => return Err(format!("Card elevation `{other}` has no GPUI equivalent")),
    };
    let mut card = Card::new()
        .variant(variant)
        .elevation(elevation)
        .children(children);
    if let Some(width) = props.number("width")? {
        card = card.w(px(width));
    }
    Ok(card.into_any_element())
}

fn text(props: &mut Props<'_>, content: String) -> Result<AnyElement, String> {
    let role = match props.str("type")?.unwrap_or("body") {
        "body" => TextRole::Body,
        "large" => TextRole::Large,
        "label" => TextRole::Label,
        "supporting" => TextRole::Supporting,
        "code" => TextRole::Code,
        "display-1" => TextRole::Display1,
        "display-2" => TextRole::Display2,
        "display-3" => TextRole::Display3,
        other => return Err(format!("Text type `{other}` has no GPUI equivalent")),
    };
    // GPUI text is always its own box; Astryx draws the same with `block`.
    match props.str("display")? {
        None | Some("block") => {}
        Some(other) => return Err(format!("Text display `{other}` has no GPUI equivalent")),
    }
    let mut text = Text::new(content).role(role);
    if let Some(color) = props.str("color")? {
        text = text.color(text_color(color)?);
    }
    Ok(text.into_any_element())
}

fn heading(props: &mut Props<'_>, content: String) -> Result<AnyElement, String> {
    let level = props.number("level")?.ok_or("prop `level` is required")?;
    if !(1.0..=6.0).contains(&level) || level.fract() != 0.0 {
        return Err(format!("Heading level {level} is not 1 to 6"));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked above"
    )]
    Ok(Heading::new(level as u8, content).into_any_element())
}

fn switch(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let size = match props.str("size")?.unwrap_or("md") {
        "sm" => ControlSize::Sm,
        "md" => ControlSize::Md,
        other => return Err(format!("Switch size `{other}` has no GPUI equivalent")),
    };
    let value = props.bool("value")?.ok_or("prop `value` is required")?;
    Ok(Switch::new(id, props.required_str("label")?.to_owned())
        .checked(value)
        .size(size)
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false))
        .into_any_element())
}

fn checkbox(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let size = match props.str("size")?.unwrap_or("md") {
        "sm" => ControlSize::Sm,
        "md" => ControlSize::Md,
        other => {
            return Err(format!(
                "CheckboxInput size `{other}` has no GPUI equivalent"
            ));
        }
    };
    let (checked, indeterminate) = match props.get("value") {
        Some(Value::Bool(value)) => (*value, false),
        Some(Value::String(s)) if s == "indeterminate" => (false, true),
        Some(other) => {
            return Err(format!(
                "CheckboxInput value {other} has no GPUI equivalent"
            ));
        }
        None => return Err("prop `value` is required".into()),
    };
    Ok(Checkbox::new(id, props.required_str("label")?.to_owned())
        .checked(checked)
        .indeterminate(indeterminate)
        .size(size)
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false))
        .into_any_element())
}

fn progress_bar(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let variant = match props.str("variant")?.unwrap_or("accent") {
        "accent" => ProgressBarVariant::Accent,
        "success" => ProgressBarVariant::Success,
        "warning" => ProgressBarVariant::Warning,
        "error" => ProgressBarVariant::Error,
        "neutral" => ProgressBarVariant::Neutral,
        other => {
            return Err(format!(
                "ProgressBar variant `{other}` has no GPUI equivalent"
            ));
        }
    };
    let mut bar = ProgressBar::new(id, props.required_str("label")?.to_owned())
        .variant(variant)
        .value_label(props.bool("hasValueLabel")?.unwrap_or(false))
        .indeterminate(props.bool("isIndeterminate")?.unwrap_or(false))
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false));
    if let Some(value) = props.number("value")? {
        bar = bar.value(value);
    }
    if let Some(max) = props.number("max")? {
        bar = bar.max(max);
    }
    Ok(bar.into_any_element())
}

fn radio_list(
    props: &mut Props<'_>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let size = match props.str("size")?.unwrap_or("md") {
        "sm" => ControlSize::Sm,
        "md" => ControlSize::Md,
        other => return Err(format!("RadioList size `{other}` has no GPUI equivalent")),
    };
    let orientation = match props.str("orientation")?.unwrap_or("vertical") {
        "vertical" => Axis::Vertical,
        "horizontal" => Axis::Horizontal,
        other => {
            return Err(format!(
                "RadioList orientation `{other}` has no GPUI equivalent"
            ));
        }
    };
    let mut list = RadioList::new(id, props.required_str("label")?.to_owned())
        .value(props.required_str("value")?.to_owned())
        .orientation(orientation)
        .size(size)
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false));
    if let Some(description) = props.str("description")? {
        list = list.description(description.to_owned());
    }
    for child in children.components()? {
        if child.component != "RadioListItem" {
            return Err(format!(
                "a RadioList child must be a RadioListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("RadioListItem does not take children".into());
        }
        let mut props = Props::new(child.props);
        let mut item = RadioListItem::new(
            props.required_str("value")?.to_owned(),
            props.required_str("label")?.to_owned(),
        )
        .disabled(props.bool("isDisabled")?.unwrap_or(false));
        if let Some(description) = props.str("description")? {
            item = item.description(description.to_owned());
        }
        props.finish("RadioListItem")?;
        list = list.item(item);
    }
    Ok(list.into_any_element())
}

fn divider(props: &mut Props<'_>) -> Result<AnyElement, String> {
    let mut divider = match props.str("orientation")?.unwrap_or("horizontal") {
        "horizontal" => Divider::horizontal(),
        "vertical" => Divider::vertical(),
        other => {
            return Err(format!(
                "Divider orientation `{other}` has no GPUI equivalent"
            ));
        }
    };
    divider = divider.variant(match props.str("variant")?.unwrap_or("subtle") {
        "subtle" => DividerVariant::Subtle,
        "strong" => DividerVariant::Strong,
        other => return Err(format!("Divider variant `{other}` has no GPUI equivalent")),
    });
    if let Some(label) = props.str("label")? {
        divider = divider.label(label.to_owned());
    }
    // A divider fills its parent, which a case shrinks to fit; `style` gives
    // it a size, as a page would.
    match props.get("style") {
        None => {}
        Some(Value::Object(style)) => {
            for (key, value) in style {
                let length = value
                    .as_f64()
                    .ok_or_else(|| format!("Divider style `{key}` must be a number"))?;
                #[expect(clippy::cast_possible_truncation, reason = "CSS pixels fit an f32")]
                let length = px(length as f32);
                divider = match key.as_str() {
                    "width" => divider.w(length),
                    "height" => divider.h(length),
                    other => return Err(format!("Divider style `{other}` is not mapped")),
                };
            }
        }
        Some(other) => return Err(format!("prop `style` must be an object, got {other}")),
    }
    Ok(divider.into_any_element())
}

fn text_color(color: &str) -> Result<TextColor, String> {
    Ok(match color {
        "primary" => TextColor::Primary,
        "secondary" => TextColor::Secondary,
        "disabled" => TextColor::Disabled,
        "accent" => TextColor::Accent,
        "inherit" => TextColor::Inherit,
        other => return Err(format!("Text color `{other}` has no GPUI equivalent")),
    })
}

/// A case's `children`: text, one child component, or a list of them.
struct Children<'a> {
    value: Option<&'a Value>,
    used: bool,
}

impl<'a> Children<'a> {
    fn text(&mut self) -> Result<String, String> {
        self.used = true;
        match self.value {
            Some(Value::String(s)) => Ok(s.clone()),
            Some(other) => Err(format!("children must be text, got {other}")),
            None => Err("children are required".into()),
        }
    }

    fn elements(&mut self, parent: &ElementId) -> Result<Vec<AnyElement>, String> {
        self.components()?
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let id = ElementId::Name(format!("{parent}-{i}").into());
                node(child.component, child.props, child.children, id)
            })
            .collect()
    }

    /// Child components, for a parent that reads them as data rather than
    /// drawing them as they are.
    fn components(&mut self) -> Result<Vec<Child<'a>>, String> {
        static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
        self.used = true;
        let list = match self.value {
            None => return Ok(Vec::new()),
            Some(Value::Array(list)) => list.iter().collect(),
            Some(one) => vec![one],
        };
        list.into_iter()
            .map(|child| {
                let Value::Object(child) = child else {
                    return Err(format!(
                        "a child must be {{\"component\", \"props\", \"children\"}}, got {child}"
                    ));
                };
                let component = child
                    .get("component")
                    .and_then(Value::as_str)
                    .ok_or("a child needs a `component`")?;
                let props = match child.get("props") {
                    None => &*EMPTY,
                    Some(Value::Object(props)) => props,
                    Some(other) => {
                        return Err(format!("child props must be an object, got {other}"));
                    }
                };
                if let Some(key) = child
                    .keys()
                    .find(|k| !["component", "props", "children"].contains(&k.as_str()))
                {
                    return Err(format!("unknown child field `{key}`"));
                }
                Ok(Child {
                    component,
                    props,
                    children: child.get("children"),
                })
            })
            .collect()
    }
}

/// A child component as a case writes it.
struct Child<'a> {
    component: &'a str,
    props: &'a Map<String, Value>,
    children: Option<&'a Value>,
}

/// Web props, tracking which ones a mapping read.
struct Props<'a> {
    map: &'a Map<String, Value>,
    used: BTreeSet<&'a str>,
}

impl<'a> Props<'a> {
    fn new(map: &'a Map<String, Value>) -> Self {
        Self {
            map,
            used: BTreeSet::new(),
        }
    }

    fn get(&mut self, key: &'a str) -> Option<&'a Value> {
        self.used.insert(key);
        self.map.get(key)
    }

    fn str(&mut self, key: &'a str) -> Result<Option<&'a str>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(other) => Err(format!("prop `{key}` must be a string, got {other}")),
        }
    }

    fn required_str(&mut self, key: &'a str) -> Result<&'a str, String> {
        self.str(key)?
            .ok_or_else(|| format!("prop `{key}` is required"))
    }

    fn bool(&mut self, key: &'a str) -> Result<Option<bool>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(other) => Err(format!("prop `{key}` must be a boolean, got {other}")),
        }
    }

    #[expect(clippy::cast_possible_truncation, reason = "CSS pixels fit an f32")]
    fn number(&mut self, key: &'a str) -> Result<Option<f32>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Number(n)) => Ok(n.as_f64().map(|n| n as f32)),
            Some(other) => Err(format!("prop `{key}` must be a number, got {other}")),
        }
    }

    fn finish(self, component: &str) -> Result<(), String> {
        let unused: Vec<_> = self
            .map
            .keys()
            .filter(|k| !self.used.contains(k.as_str()))
            .map(String::as_str)
            .collect();
        if unused.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{component} props with no GPUI mapping: {} (add them to crates/parity/src/cases.rs)",
                unused.join(", ")
            ))
        }
    }
}
