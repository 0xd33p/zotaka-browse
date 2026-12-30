use super::SameSite;

pub(super) struct ParsedCookie {
    pub name: String,
    pub value: String,
    pub path: Option<String>,
    pub domain: Option<String>,
    pub expires: Option<u64>,
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<SameSite>,
}

pub(super) fn parse_cookie_string(header: &str) -> Option<ParsedCookie> {
    let mut segments = header.split(';');
    let first = segments.next()?.trim();
    let (name, value) = first.split_once('=')?;
    let name = name.trim();
    if !valid_cookie_name(name) {
        return None;
    }
    let value = value.trim();
    if value.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
        return None;
    }
    let mut parsed = ParsedCookie {
        name: name.to_owned(),
        value: value.to_owned(),
        path: None,
        domain: None,
        expires: None,
        max_age: None,
        secure: false,
        http_only: false,
        same_site: None,
    };
    for segment in segments {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        let (attribute, attribute_value) = match segment.split_once('=') {
            Some((attribute, value)) => (attribute.trim(), value.trim()),
            None => (segment, ""),
        };
        match attribute.to_ascii_lowercase().as_str() {
            "path" => {
                if attribute_value.starts_with('/') {
                    parsed.path = Some(attribute_value.to_owned());
                }
            }
            "domain" => {
                let domain = attribute_value.trim_start_matches('.').to_ascii_lowercase();
                if !domain.is_empty() {
                    parsed.domain = Some(domain);
                }
            }
            "expires" => {
                if let Some(timestamp) = parse_http_date(attribute_value) {
                    parsed.expires = Some(timestamp);
                }
            }
            "max-age" => {
                if let Ok(seconds) = attribute_value.trim().parse::<i64>() {
                    parsed.max_age = Some(seconds);
                }
            }
            "secure" => parsed.secure = true,
            "httponly" => parsed.http_only = true,
            "samesite" => {
                parsed.same_site = match attribute_value.to_ascii_lowercase().as_str() {
                    "strict" => Some(SameSite::Strict),
                    "lax" => Some(SameSite::Lax),
                    "none" => Some(SameSite::None),
                    _ => None,
                };
            }
            _ => {}
        }
    }
    Some(parsed)
}

pub(super) fn valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

pub(super) fn parse_http_date(input: &str) -> Option<u64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((_, rest)) = trimmed.split_once(',') {
        let tokens = rest.split_whitespace().collect::<Vec<_>>();
        return match tokens.as_slice() {
            [day, month, year, time, zone] if zone.eq_ignore_ascii_case("GMT") => {
                let year = year.parse::<i64>().ok()?;
                parse_civil(day, month, year, time)
            }
            [date, time, zone] if zone.eq_ignore_ascii_case("GMT") => {
                let (day, month, year) = parse_rfc850_date(date)?;
                parse_civil(&day, &month, year, time)
            }
            _ => None,
        };
    }
    let tokens = trimmed.split_whitespace().collect::<Vec<_>>();
    match tokens.as_slice() {
        [_weekday, month, day, time, year] => {
            let year = year.parse::<i64>().ok()?;
            parse_civil(day, month, year, time)
        }
        _ => None,
    }
}

fn parse_rfc850_date(text: &str) -> Option<(String, String, i64)> {
    let mut parts = text.split('-');
    let day = parts.next()?.to_owned();
    let month = parts.next()?.to_owned();
    let year = parts.next()?.to_owned();
    if parts.next().is_some() {
        return None;
    }
    let mut year = year.parse::<i64>().ok()?;
    if year < 70 {
        year += 2000;
    } else if year < 100 {
        year += 1900;
    }
    Some((day, month, year))
}

fn parse_civil(day: &str, month: &str, year: i64, time: &str) -> Option<u64> {
    let day = day.parse::<u32>().ok()?;
    let month = month_number(month)?;
    let mut time_parts = time.split(':');
    let hour = time_parts.next()?.parse::<u32>().ok()?;
    let minute = time_parts.next()?.parse::<u32>().ok()?;
    let second = time_parts.next()?.parse::<u32>().ok()?;
    if time_parts.next().is_some()
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds =
        days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
    Some(seconds.max(0) as u64)
}

fn month_number(month: &str) -> Option<u32> {
    match month.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_prime + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub(super) fn default_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(index) => request_path[..index].to_owned(),
    }
}
