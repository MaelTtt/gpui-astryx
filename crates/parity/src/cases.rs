//! Astryx web props to gpui-astryx builders. Each component maps the web
//! props it supports; any other prop is an error, so a case can never pass
//! by silently dropping what Astryx draws.

use std::collections::BTreeSet;

use gpui_astryx::{
    AnyElement, AstryxValue, Axis, Badge, Button, Card, Checkbox, Divider, DividerVariant,
    ElementId, Heading, InputStatus, InputStatusType, IntoElement as _, ParentElement as _,
    ProgressBar, RadioList, RadioListItem, Styled as _, Switch, Text, TextArea, TextColor,
    TextInput, TextRole, px,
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
        "TextInput" => text_input(&mut props, id)?,
        "TextArea" => text_area(&mut props, id)?,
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
    Ok(Button::new(id, props.required_str("label")?.to_owned())
        .variant(props.choice("variant")?.unwrap_or_default())
        .size(props.choice("size")?.unwrap_or_default())
        .elevation(props.choice("elevation")?.unwrap_or_default())
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .into_any_element())
}

fn badge(props: &mut Props<'_>) -> Result<AnyElement, String> {
    Ok(Badge::new(props.required_str("label")?.to_owned())
        .variant(props.choice("variant")?.unwrap_or_default())
        .into_any_element())
}

fn card(props: &mut Props<'_>, children: Vec<AnyElement>) -> Result<AnyElement, String> {
    let mut card = Card::new()
        .variant(props.choice("variant")?.unwrap_or_default())
        .elevation(props.choice("elevation")?.unwrap_or_default())
        .children(children);
    if let Some(width) = props.number("width")? {
        card = card.w(px(width));
    }
    Ok(card.into_any_element())
}

fn text(props: &mut Props<'_>, content: String) -> Result<AnyElement, String> {
    // GPUI text is always its own box; Astryx draws the same with `block`.
    match props.str("display")? {
        None | Some("block") => {}
        Some(other) => return Err(format!("Text display `{other}` has no GPUI equivalent")),
    }
    let mut text = Text::new(content).role(props.choice::<TextRole>("type")?.unwrap_or_default());
    if let Some(color) = props.choice::<TextColor>("color")? {
        text = text.color(color);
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
    let value = props.bool("value")?.ok_or("prop `value` is required")?;
    Ok(Switch::new(id, props.required_str("label")?.to_owned())
        .checked(value)
        .size(props.choice("size")?.unwrap_or_default())
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false))
        .into_any_element())
}

fn checkbox(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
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
        .size(props.choice("size")?.unwrap_or_default())
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false))
        .into_any_element())
}

fn progress_bar(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let mut bar = ProgressBar::new(id, props.required_str("label")?.to_owned())
        .variant(props.choice("variant")?.unwrap_or_default())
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

fn text_input(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let masked = match props.str("type")? {
        None | Some("text") => false,
        Some("password") => true,
        Some(other) => return Err(format!("TextInput type `{other}` has no GPUI equivalent")),
    };
    let mut input = TextInput::new(id, props.required_str("label")?.to_owned())
        .value(props.required_str("value")?.to_owned())
        .masked(masked)
        .size(props.choice("size")?.unwrap_or_default())
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .read_only(props.bool("isReadOnly")?.unwrap_or(false))
        .optional(props.bool("isOptional")?.unwrap_or(false))
        .required(props.bool("isRequired")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false));
    if let Some(placeholder) = props.str("placeholder")? {
        input = input.placeholder(placeholder.to_owned());
    }
    if let Some(description) = props.str("description")? {
        input = input.description(description.to_owned());
    }
    if let Some(width) = props.number("width")? {
        input = input.width(px(width));
    }
    if let Some(status) = input_status(props, "TextInput")? {
        input = input.status(status);
    }
    Ok(input.into_any_element())
}

fn text_area(props: &mut Props<'_>, id: ElementId) -> Result<AnyElement, String> {
    let mut area = TextArea::new(id, props.required_str("label")?.to_owned())
        .value(props.required_str("value")?.to_owned())
        .size(props.choice("size")?.unwrap_or_default())
        .disabled(props.bool("isDisabled")?.unwrap_or(false))
        .read_only(props.bool("isReadOnly")?.unwrap_or(false))
        .optional(props.bool("isOptional")?.unwrap_or(false))
        .required(props.bool("isRequired")?.unwrap_or(false))
        .label_hidden(props.bool("isLabelHidden")?.unwrap_or(false));
    if let Some(rows) = props.count("rows")? {
        area = area.rows(rows);
    }
    if let Some(max_length) = props.count("maxLength")? {
        area = area.max_length(max_length);
    }
    if let Some(placeholder) = props.str("placeholder")? {
        area = area.placeholder(placeholder.to_owned());
    }
    if let Some(description) = props.str("description")? {
        area = area.description(description.to_owned());
    }
    if let Some(width) = props.number("width")? {
        area = area.width(px(width));
    }
    if let Some(status) = input_status(props, "TextArea")? {
        area = area.status(status);
    }
    Ok(area.into_any_element())
}

/// An Astryx `status` object, `{type, message?}`.
fn input_status(props: &mut Props<'_>, component: &str) -> Result<Option<InputStatus>, String> {
    match props.get("status") {
        None => Ok(None),
        Some(Value::Object(status)) => {
            let mut status = Props::new(status);
            let kind = status
                .choice::<InputStatusType>("type")?
                .ok_or("status needs a `type`")?;
            let mut value = InputStatus::new(kind);
            if let Some(message) = status.str("message")? {
                value = value.message(message.to_owned());
            }
            status.finish(&format!("{component} status"))?;
            Ok(Some(value))
        }
        Some(other) => Err(format!("prop `status` must be an object, got {other}")),
    }
}

fn radio_list(
    props: &mut Props<'_>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let mut list = RadioList::new(id, props.required_str("label")?.to_owned())
        .value(props.required_str("value")?.to_owned())
        .orientation(props.choice("orientation")?.unwrap_or(Axis::Vertical))
        .size(props.choice("size")?.unwrap_or_default())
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
    let mut divider = match props.choice("orientation")?.unwrap_or(Axis::Horizontal) {
        Axis::Horizontal => Divider::horizontal(),
        Axis::Vertical => Divider::vertical(),
    };
    divider = divider.variant(
        props
            .choice::<DividerVariant>("variant")?
            .unwrap_or_default(),
    );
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

    /// An option prop, by its Astryx name.
    fn choice<T: AstryxValue>(&mut self, key: &'a str) -> Result<Option<T>, String> {
        let Some(name) = self.str(key)? else {
            return Ok(None);
        };
        T::from_astryx_name(name).map(Some).ok_or_else(|| {
            let known: Vec<_> = T::ALL.iter().map(|v| v.astryx_name()).collect();
            format!(
                "prop `{key}` value `{name}` has no GPUI equivalent (GPUI has {})",
                known.join(", ")
            )
        })
    }

    #[expect(clippy::cast_possible_truncation, reason = "CSS pixels fit an f32")]
    fn number(&mut self, key: &'a str) -> Result<Option<f32>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Number(n)) => Ok(n.as_f64().map(|n| n as f32)),
            Some(other) => Err(format!("prop `{key}` must be a number, got {other}")),
        }
    }

    /// A non-negative whole number prop.
    fn count(&mut self, key: &'a str) -> Result<Option<usize>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Number(n)) => n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .map(Some)
                .ok_or_else(|| format!("prop `{key}` must be a whole number, got {n}")),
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use gpui_astryx::{
        AstryxValue, Axis, BadgeVariant, ButtonSize, ButtonVariant, CardVariant, ControlSize,
        DividerVariant, Elevation, InputStatusType, ProgressBarVariant, TextAreaSize, TextColor,
        TextInputSize, TextRole,
    };
    use serde_json::Value;

    fn names<T: AstryxValue>() -> Vec<&'static str> {
        T::ALL.iter().map(|v| v.astryx_name()).collect()
    }

    /// The string literals of a TypeScript union such as `'sm' | 'md'`.
    fn literals(ty: &str) -> Vec<&str> {
        ty.split('|')
            .filter_map(|part| part.trim().strip_prefix('\'')?.strip_suffix('\''))
            .collect()
    }

    /// Every option enum offers exactly the values Astryx documents for its
    /// prop, so an Astryx release that adds one fails here.
    #[test]
    fn options_match_astryx_contracts() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let checks = [
            ("Button", "variant", names::<ButtonVariant>()),
            ("Button", "size", names::<ButtonSize>()),
            ("Button", "elevation", names::<Elevation>()),
            ("Badge", "variant", names::<BadgeVariant>()),
            ("Card", "variant", names::<CardVariant>()),
            ("Card", "elevation", names::<Elevation>()),
            ("Text", "type", names::<TextRole>()),
            ("Text", "color", names::<TextColor>()),
            ("Divider", "variant", names::<DividerVariant>()),
            ("Divider", "orientation", names::<Axis>()),
            ("Switch", "size", names::<ControlSize>()),
            ("CheckboxInput", "size", names::<ControlSize>()),
            ("RadioList", "size", names::<ControlSize>()),
            ("RadioList", "orientation", names::<Axis>()),
            ("ProgressBar", "variant", names::<ProgressBarVariant>()),
            ("TextInput", "size", names::<TextInputSize>()),
            ("TextArea", "size", names::<TextAreaSize>()),
        ];
        let mut problems = Vec::new();
        for (component, prop, ours) in checks {
            let ty = contracts["components"][component]["props"]
                .as_array()
                .and_then(|props| props.iter().find(|p| p["name"] == prop))
                .and_then(|p| p["type"].as_str())
                .unwrap_or_else(|| panic!("Astryx documents no {component} `{prop}`"));
            let astryx: BTreeSet<&str> = literals(ty).into_iter().collect();
            let ours: BTreeSet<&str> = ours.into_iter().collect();
            if astryx != ours {
                problems.push(format!(
                    "{component} `{prop}`: Astryx has {astryx:?}, gpui-astryx {ours:?}"
                ));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// Astryx documents a status as an object type; its `type` literals are
    /// the status types.
    #[test]
    fn input_status_types_match_astryx() {
        let contracts: Value =
            serde_json::from_str(include_str!("../../../parity/contracts.json")).expect("json");
        let ty = contracts["components"]["TextInput"]["props"]
            .as_array()
            .and_then(|props| props.iter().find(|p| p["name"] == "status"))
            .and_then(|p| p["type"].as_str())
            .expect("Astryx documents TextInput `status`");
        let inner = ty
            .split("type:")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .expect("status has a `type` field");
        let astryx: BTreeSet<&str> = literals(inner).into_iter().collect();
        let ours: BTreeSet<&str> = names::<InputStatusType>().into_iter().collect();
        assert_eq!(astryx, ours);
    }
}
