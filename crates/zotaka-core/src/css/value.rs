#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Percent(f32),
}

impl Length {
    pub fn resolve(self, reference: f32) -> f32 {
        match self {
            Self::Px(value) => value,
            Self::Percent(value) => reference * value / 100.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LengthAuto {
    Auto,
    Length(Length),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeValue {
    Auto,
    Length(Length),
}

pub struct Context {
    pub font_size: f32,
    pub root_font_size: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
}

impl Context {
    pub fn resolve_length(&self, raw: &str) -> Option<Length> {
        let raw = raw.trim().to_ascii_lowercase();
        if let Some(number) = raw.strip_suffix('%') {
            let value = number.trim().parse::<f32>().ok()?;
            return valid_number(value).then_some(Length::Percent(value));
        }
        if raw == "0" {
            return Some(Length::Px(0.0));
        }
        let (value, unit) = split_unit(&raw)?;
        let resolved = match unit.as_str() {
            "px" => value,
            "em" => value * self.font_size,
            "rem" => value * self.root_font_size,
            "vw" => value * self.viewport_width / 100.0,
            "vh" => value * self.viewport_height / 100.0,
            "pt" => value * 96.0 / 72.0,
            _ => return None,
        };
        valid_number(resolved).then_some(Length::Px(resolved))
    }

    pub fn resolve_size(&self, raw: &str) -> Option<SizeValue> {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("auto") {
            return Some(SizeValue::Auto);
        }
        if raw.eq_ignore_ascii_case("none") {
            return Some(SizeValue::Auto);
        }
        Some(SizeValue::Length(self.resolve_length(raw)?))
    }

    pub fn resolve_length_auto(&self, raw: &str) -> Option<LengthAuto> {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("auto") {
            return Some(LengthAuto::Auto);
        }
        Some(LengthAuto::Length(self.resolve_length(raw)?))
    }

    pub fn resolve_font_size(&self, raw: &str) -> Option<f32> {
        let raw = raw.trim().to_ascii_lowercase();
        if raw == "0" {
            return Some(0.0);
        }
        if let Some(number) = raw.strip_suffix('%') {
            let value = number.trim().parse::<f32>().ok()?;
            return (value > 0.0).then_some(self.font_size * value / 100.0);
        }
        let (value, unit) = split_unit(&raw)?;
        let resolved = match unit.as_str() {
            "px" => value,
            "em" => value * self.font_size,
            "rem" => value * self.root_font_size,
            "vw" => value * self.viewport_width / 100.0,
            "vh" => value * self.viewport_height / 100.0,
            "pt" => value * 96.0 / 72.0,
            _ => return None,
        };
        (resolved > 0.0).then_some(resolved)
    }
}

pub fn split_unit(raw: &str) -> Option<(f32, String)> {
    let index = raw
        .char_indices()
        .find_map(|(index, character)| {
            (!character.is_ascii_digit()
                && character != '.'
                && character != '-'
                && character != '+')
                .then_some(index)
        })
        .unwrap_or(raw.len());
    if index == 0 || index == raw.len() {
        return None;
    }
    let value = raw[..index].parse::<f32>().ok()?;
    valid_number(value).then(|| (value, raw[index..].to_owned()))
}

pub fn split_components(raw: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote = None;
    for character in raw.chars() {
        match quote {
            Some(active) => {
                current.push(character);
                if character == active {
                    quote = None;
                }
            }
            None => match character {
                '"' | '\'' => {
                    quote = Some(character);
                    current.push(character);
                }
                '(' => {
                    depth += 1;
                    current.push(character);
                }
                ')' => {
                    depth = depth.saturating_sub(1);
                    current.push(character);
                }
                whitespace if whitespace.is_whitespace() && depth == 0 => {
                    if !current.is_empty() {
                        parts.push(std::mem::take(&mut current));
                    }
                }
                other => current.push(other),
            },
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn valid_number(value: f32) -> bool {
    value.is_finite()
}
