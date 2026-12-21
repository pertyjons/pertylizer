//! A node's fields as an editor sees them: the register's limits, units and
//! choices, with the authored presentation where one exists.
pub(super) mod grid;
use crate::components::LogScale;
use crate::document::Error;
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};
use synth_project_v2::authoring::{
    parameter_domains::{self, ChoiceOption, ParameterDomain},
    parameter_fields::ParameterOwner,
    presentation::{self, Tier},
};

/// Where a control's preferred travel lies, in native units.
#[derive(Clone, Debug)]
pub(super) struct Travel {
    pub minimum: f32,
    pub maximum: f32,
    pub curve: Curve,
    /// A progressive dial's fixed logarithmic scale, which a typed value
    /// never widens. See `LogScale`.
    pub scale: Option<LogScale>,
}

/// Fields with a progressive dial: the lowest and highest value of its scale,
/// and the value from which it is drawn warm, in native units. The native
/// range must hold the whole scale. LFO Rate turns warm at 20 Hz, where its
/// modulation stops being heard as movement and is heard as sidebands.
const PROGRESSIVE: &[(&str, &str, f32, f32, f32)] = &[("lfo", "/rate", 0.01, 1000.0, 20.0)];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Curve {
    Linear,
    Logarithmic,
    Quadratic,
}

#[derive(Clone, Debug)]
pub(super) enum Kind {
    Dial(Travel),
    Step {
        minimum: i64,
        maximum: i64,
    },
    Switch,
    /// A fixed set of values. `exact` adds typed entry where the authored type
    /// also admits values between the renderer's settings. `groups` names the
    /// heading an option is listed under, by its value's JSON token; a grouped
    /// option's label is its name within the group.
    Choice {
        options: Vec<ChoiceOption>,
        exact: Option<Travel>,
        groups: BTreeMap<String, String>,
    },
    /// An identity shown and typed as its native JSON token.
    Reference(parameter_domains::grid::Exact),
}

/// The part of a card a field belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub group: usize,
    pub title: &'static str,
    pub advanced: bool,
}

impl Place {
    const OPENING: Self = Self {
        group: 0,
        title: "",
        advanced: false,
    };
}

pub(super) struct Field {
    pub place: Place,
    /// The address relative to the node, `/attack` or `/segments/2/level`.
    pub path: String,
    pub label: String,
    /// The caption on a card, where the column or row supplies the context.
    pub caption: String,
    /// Everything known about the field: shown in the tree.
    pub help: String,
    /// What the field is and where its dial travels: a card's small tooltip.
    pub hint: String,
    pub readout: Readout,
    pub kind: Kind,
    pub value: Value,
    /// What Reset restores. A required reference keeps its current value.
    pub reset: Value,
    /// Whether a number in the address is an array position. A Script
    /// parameter's number is its stable identity instead.
    pub indexed: bool,
}

impl Field {
    /// The address as an element key and tree key suffix.
    pub fn key(&self) -> &str {
        self.path.trim_start_matches('/')
    }
    /// A value of this field as a reader sees it.
    pub fn shown(&self, value: &Value) -> String {
        match &self.kind {
            Kind::Choice {
                options, groups, ..
            } => options
                .iter()
                .find(|option| option.value == *value)
                .map_or_else(
                    || value.to_string(),
                    |option| match groups.get(&option.value.to_string()) {
                        Some(group) => format!("{group} › {}", option.label),
                        None => option.label.clone(),
                    },
                ),
            Kind::Switch => if value == &Value::Bool(true) {
                "On"
            } else {
                "Off"
            }
            .into(),
            Kind::Dial(_) => serde_json::from_value(value.clone()).map_or_else(
                |_| value.to_string(),
                |native| self.readout.with_unit(&self.readout.compact(native)),
            ),
            Kind::Step { .. } | Kind::Reference(_) => self.readout.with_unit(&value.to_string()),
        }
    }
    /// The array, row and column of an indexed field.
    pub fn cell(&self) -> Option<(&str, usize, &str)> {
        if !self.indexed {
            return None;
        }
        let mut parts = self.key().splitn(3, '/');
        let array = parts.next()?;
        let row = parts.next()?.parse().ok()?;
        Some((array, row, parts.next().unwrap_or(array)))
    }
}

/// How a native number is read and typed.
#[derive(Clone)]
pub(super) struct Readout {
    scale: Scale,
    pub unit: Rc<str>,
}
#[derive(Clone, Copy)]
enum Scale {
    Native,
    Percent,
    Register(&'static ParameterDomain),
}

impl Readout {
    fn of(domain: &'static ParameterDomain) -> Self {
        // Units that only exist to make travel ends whole numbers read better
        // as the native quantity they subdivide.
        let (scale, unit) = match domain.display_unit {
            "hundredths of native value" => (Scale::Native, "×"),
            "tenths of Q" => (Scale::Native, "Q"),
            "mHz" => (Scale::Native, "Hz"),
            "% of unity gain" => (Scale::Register(domain), "%"),
            "integer" | "integer seed" => (Scale::Native, ""),
            "degrees" => (Scale::Register(domain), "°"),
            "semitones" => (Scale::Register(domain), "st"),
            "cents" => (Scale::Register(domain), "ct"),
            "octaves" => (Scale::Register(domain), "oct"),
            "ratio" => (Scale::Register(domain), ":1"),
            "1/64 beat" => (Scale::Register(domain), "/64"),
            unit => (Scale::Register(domain), unit),
        };
        Self {
            scale,
            unit: unit.into(),
        }
    }

    /// Module parameters store f32 values, while InlineDecimal formats f64.
    pub fn inspector_format(&self) -> pert_ui::NumberFormat<f64> {
        let display = self.clone();
        let parse = self.clone();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "The bound parameter supplies finite f32 values"
        )]
        pert_ui::NumberFormat::new(
            "-000000000.0000",
            move |value| display.exact(value as f32),
            move |text| {
                parse
                    .native_token(text.trim())
                    .and_then(|token| token.parse().ok())
                    .ok_or(pert_ui::NumberInputError::InvalidNumber)
            },
        )
    }

    /// One display step in native units. Shift gives a tenth of this.
    pub fn inspector_step(&self) -> f64 {
        match self.scale {
            Scale::Percent => 0.01,
            Scale::Register(domain) if domain.display_unit == "s" => 0.01,
            Scale::Register(domain) => domain.to_native(1.0),
            Scale::Native => 0.01,
        }
    }

    /// Every authored digit.
    pub fn exact(&self, native: f32) -> String {
        match self.scale {
            Scale::Native if native != 0.0 && !(1e-6..1e9).contains(&native.abs()) => {
                format!("{native:e}")
            }
            Scale::Native => native.to_string(),
            Scale::Percent => parameter_domains::display_percent(native),
            Scale::Register(domain) => domain.display_text(native),
        }
    }

    /// Four significant digits, for a readout that must fit its cell.
    pub fn compact(&self, native: f32) -> String {
        let exact = self.exact(native);
        let Ok(value) = exact.parse::<f64>() else {
            return exact;
        };
        let magnitude = value.abs();
        if magnitude != 0.0 && !(1e-4..1e6).contains(&magnitude) {
            return format!("{value:.2e}");
        }
        let decimals = match magnitude {
            m if m >= 1000.0 => 0,
            m if m >= 100.0 => 1,
            m if m >= 10.0 => 2,
            m if m >= 0.1 => 3,
            _ => 5,
        };
        let rounded = format!("{value:.decimals$}");
        if rounded.contains('.') {
            rounded
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        } else {
            rounded
        }
    }

    pub fn with_unit(&self, text: &str) -> String {
        match &*self.unit {
            "" => text.to_owned(),
            "°" | ":1" | "/64" | "%" => format!("{text}{}", self.unit),
            unit => format!("{text} {unit}"),
        }
    }

    /// The native JSON token for text typed in the readout's unit.
    pub fn native_token(&self, text: &str) -> Option<String> {
        match self.scale {
            Scale::Native => Some(text.to_owned()),
            Scale::Percent => parameter_domains::parse_percent(text).ok(),
            Scale::Register(domain) => domain.display_token_to_native(text).ok(),
        }
    }
}

fn travel(domain: &ParameterDomain) -> Option<Travel> {
    let minimum = domain.to_native(domain.minimum? as f64) as f32;
    let maximum = domain.to_native(domain.maximum? as f64) as f32;
    let scale = PROGRESSIVE
        .iter()
        .find(|(variant, path, ..)| (*variant, *path) == (domain.variant, domain.path))
        .filter(|(.., low, high, _)| {
            domain.native_bounds.is_some_and(|bounds| {
                bounds.minimum <= f64::from(*low) && bounds.maximum >= f64::from(*high)
            })
        })
        .and_then(|(.., low, high, warm)| LogScale::new(*low, *high, *warm));
    Some(Travel {
        minimum,
        scale,
        maximum: if domain.upper_exclusive {
            maximum.next_down()
        } else {
            maximum
        },
        curve: match domain.scale {
            s if s.starts_with("logarithmic") => Curve::Logarithmic,
            "exponential" | "squared" | "quadratic (Studio)" => Curve::Quadratic,
            _ => Curve::Linear,
        },
    })
}

pub(super) fn kind(domain: &ParameterDomain) -> Result<Kind, Error> {
    if domain.authored_type == "bool" {
        return Ok(Kind::Switch);
    }
    let options = domain.choice_options()?;
    if !options.is_empty() {
        let exact = travel(domain).filter(|_| !domain.is_integer());
        return Ok(Kind::Choice {
            options,
            exact,
            groups: BTreeMap::new(),
        });
    }
    Ok(match (domain.minimum, domain.maximum) {
        (Some(minimum), Some(maximum)) if domain.is_integer() => Kind::Step { minimum, maximum },
        _ => travel(domain).map_or(
            Kind::Reference(parameter_domains::grid::Exact::Reference),
            Kind::Dial,
        ),
    })
}

/// The number of an array's first row. Segments are numbered as the loop and
/// sustain fields refer to them.
pub(super) fn first_row(array: &str) -> usize {
    usize::from(array != "segments")
}

/// A sentence-case caption for an address without authored text.
pub(super) fn caption(key: &str) -> String {
    let words: Vec<String> = key
        .split('_')
        .enumerate()
        .map(|(index, word)| match word {
            "fm" | "ir" | "er" | "dc" | "fft" | "cv" | "pw" | "q" => word.to_uppercase(),
            "freq" => "frequency".into(),
            "reg" => "register".into(),
            "len" => "length".into(),
            "vel" => "velocity".into(),
            "sens" => "sensitivity".into(),
            "pos" => "position".into(),
            "seq" => "sequence".into(),
            _ if index == 0 && word.len() == 1 => word.to_uppercase(),
            _ => word.into(),
        })
        .collect();
    let text = words.join(" ");
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// The register's note on a field, shown under its description.
pub(super) fn help(domain: &ParameterDomain) -> String {
    let mut lines = Vec::new();
    if let Some(bounds) = domain.native_bounds {
        let bound_text = |value: f64| {
            if !domain.is_integer() && value != 0. && !(1e-8..1e12).contains(&value.abs()) {
                format!("{value:e}")
            } else {
                value.to_string()
            }
        };
        lines.push(format!(
            "Native range: {}{}, {}{} {}",
            if bounds.minimum_inclusive { "[" } else { "(" },
            bound_text(bounds.minimum),
            bound_text(bounds.maximum),
            if bounds.maximum_inclusive { "]" } else { ")" },
            domain.native_unit
        ));
    } else {
        lines.push(format!(
            "{} {}",
            domain.authored_type, domain.authored_domain
        ));
    }
    lines.extend(travel_note(domain));
    lines.push(domain.playback_note());
    lines.join("\n")
}

/// Where a field's control travels, and why its ends are there.
fn travel_note(domain: &ParameterDomain) -> Option<String> {
    let (Some(min), Some(max)) = (domain.minimum, domain.maximum) else {
        return None;
    };
    let end = if domain.upper_exclusive {
        " (upper limit excluded)"
    } else {
        ""
    };
    Some(format!(
        "Preferred travel: {min}–{max} {}{end}. {} {}",
        domain.display_unit, domain.minimum_reason, domain.maximum_reason
    ))
}

/// The configuration's keys as its type declares them.
struct Keys(Vec<String>);
impl<'de> serde::Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        impl<'de> Visitor<'de> for Reader {
            type Value = Keys;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a node configuration")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Keys, A::Error> {
                let mut keys = Vec::new();
                while let Some((key, IgnoredAny)) = map.next_entry()? {
                    keys.push(key);
                }
                Ok(Keys(keys))
            }
        }
        deserializer.deserialize_map(Reader)
    }
}

/// Reads every field of a node, in authored or declared order.
pub(super) fn read(owner: ParameterOwner<'_>) -> Result<Vec<Field>, Error> {
    match owner {
        ParameterOwner::Native(_) => native(owner),
        ParameterOwner::Script { .. } => script(owner),
    }
}

fn native(owner: ParameterOwner<'_>) -> Result<Vec<Field>, Error> {
    let ParameterOwner::Native(definition) = owner else {
        return Ok(Vec::new());
    };
    let encoded = serde_json::to_string(definition)?;
    let outer: BTreeMap<String, Keys> = serde_json::from_str(&encoded)?;
    let (variant, Keys(declared)) = outer.into_iter().next().ok_or("Missing native variant")?;
    let authored = presentation::module(&variant);
    let mut fields = Vec::new();
    for descriptor in owner.descriptors()? {
        let path = descriptor["path"].as_str().ok_or("Missing field path")?;
        let domain = parameter_domains::field(&variant, path).ok_or("Unregistered field")?;
        let mut parts = path.trim_start_matches('/').split('/');
        let root = parts.next().unwrap_or_default();
        let row = parts.next().and_then(|row| row.parse::<usize>().ok());
        let position = declared.iter().position(|key| key == root);
        let (place, order, mut label, short, about) = match authored.and_then(|m| m.field(path)) {
            Some(placed) => {
                let group = authored.and_then(|m| m.groups.get(placed.group));
                (
                    Place {
                        group: placed.group,
                        title: group.map_or("", |group| group.title),
                        advanced: group.is_some_and(|group| group.tier == Tier::Advanced),
                    },
                    placed.order,
                    placed.text.label.to_owned(),
                    placed.text.caption.to_owned(),
                    Some(placed.text.description),
                )
            }
            // A field newer than its module's text still gets a control.
            None => (
                Place::OPENING,
                position.unwrap_or(usize::MAX),
                caption(root),
                caption(root),
                None,
            ),
        };
        if let Some(row) = row {
            label = format!("{label} {}", row + first_row(root));
        }
        let kind = kind(domain)?;
        let named = match about {
            Some(about) => format!("{label} — {about}"),
            None => label.clone(),
        };
        let help = format!("{named}\n{}", help(domain));
        let hint = match travel_note(domain) {
            Some(travel) => format!("{named}\n{travel}"),
            None => named,
        };
        let value = descriptor["native_value"].clone();
        let reset = match &descriptor["default_value"] {
            Value::Null if domain.default_value.is_none() => value.clone(),
            default => default.clone(),
        };
        fields.push((
            (place.group, row.unwrap_or(0), order),
            Field {
                place,
                path: path.to_owned(),
                label,
                caption: short,
                help,
                hint,
                readout: Readout::of(domain),
                kind,
                value,
                reset,
                indexed: true,
            },
        ));
    }
    fields.sort_by_key(|(order, _)| *order);
    Ok(fields.into_iter().map(|(_, field)| field).collect())
}

fn script(owner: ParameterOwner<'_>) -> Result<Vec<Field>, Error> {
    owner
        .descriptors()?
        .into_iter()
        .map(|d| {
            let text = |key: &str| d[key].as_str();
            let number =
                |key: &str| -> Result<f32, Error> { Ok(serde_json::from_value(d[key].clone())?) };
            let name = text("name").ok_or("Missing Script parameter name")?;
            let label = text("label")
                .filter(|label| !label.trim().is_empty())
                .map_or_else(|| caption(name), str::to_owned);
            let unit = text("display_unit").unwrap_or_default();
            let (minimum, maximum) = (number("native_minimum")?, number("native_maximum")?);
            let readout = Readout {
                scale: if unit == "%" {
                    Scale::Percent
                } else {
                    Scale::Native
                },
                unit: unit.into(),
            };
            let named = text("description").map_or_else(
                || label.clone(),
                |description| format!("{label} — {description}"),
            );
            // The program declares its range; that is where the dial travels.
            let help = if minimum < maximum {
                format!(
                    "{named}\nTravel: {}–{} {unit}",
                    readout.exact(minimum),
                    readout.exact(maximum)
                )
                .trim_end()
                .to_owned()
            } else {
                named
            };
            Ok(Field {
                place: Place::OPENING,
                path: text("path").ok_or("Missing Script address")?.to_owned(),
                help: help.clone(),
                hint: help,
                caption: label.clone(),
                label,
                readout,
                // A declaration may fix its value with an empty range, which
                // no dial can travel.
                kind: if minimum < maximum {
                    Kind::Dial(Travel {
                        scale: None,
                        minimum,
                        maximum,
                        curve: Curve::Linear,
                    })
                } else {
                    Kind::Reference(parameter_domains::grid::Exact::Reference)
                },
                value: d["native_value"].clone(),
                reset: d["default_value"].clone(),
                indexed: false,
            })
        })
        .collect()
}
