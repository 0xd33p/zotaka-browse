use serde_json::Value;
use url::Url;

#[derive(Debug, Default, Clone)]
pub struct ImportMap {
    imports: Vec<(String, String)>,
    scopes: Vec<(String, Vec<(String, String)>)>,
}

impl ImportMap {
    pub fn parse_into(&mut self, json: &str, base_url: &str) -> Result<(), String> {
        let value: Value = serde_json::from_str(json)
            .map_err(|error| format!("invalid import map JSON: {error}"))?;
        let object = value
            .as_object()
            .ok_or_else(|| "import map must be a JSON object".to_owned())?;
        if let Some(imports) = object.get("imports") {
            let entries = parse_entries(imports, base_url, "imports")?;
            self.imports.extend(entries);
        }
        if let Some(scopes) = object.get("scopes") {
            let scopes = scopes
                .as_object()
                .ok_or_else(|| "import map scopes must be an object".to_owned())?;
            let base = Url::parse(base_url)
                .map_err(|error| format!("invalid import map base URL: {error}"))?;
            for (prefix, value) in scopes {
                let Ok(scope_url) = base.join(prefix) else {
                    continue;
                };
                if !matches!(scope_url.scheme(), "http" | "https") {
                    continue;
                }
                let entries = parse_entries(value, base_url, "scope")?;
                self.scopes.push((scope_url.to_string(), entries));
            }
        }
        Ok(())
    }

    pub fn resolve(&self, specifier: &str, referrer_url: &str) -> Result<String, String> {
        let referrer = Url::parse(referrer_url)
            .map_err(|error| format!("invalid module referrer URL: {error}"))?;
        let resolved = if is_relative_or_absolute(specifier) {
            referrer
                .join(specifier)
                .map_err(|error| format!("invalid module specifier {specifier:?}: {error}"))?
        } else {
            let address = self
                .resolve_bare(specifier, referrer.as_str())
                .ok_or_else(|| {
                    format!("bare module specifier {specifier:?} is not mapped by an import map")
                })?;
            Url::parse(&address)
                .map_err(|error| format!("invalid import map address {address:?}: {error}"))?
        };
        if !matches!(resolved.scheme(), "http" | "https") {
            return Err(format!(
                "unsupported module URL scheme: {}",
                resolved.scheme()
            ));
        }
        Ok(resolved.to_string())
    }

    fn resolve_bare(&self, specifier: &str, referrer: &str) -> Option<String> {
        let mut best_scope: Option<(usize, &[(String, String)])> = None;
        for (prefix, entries) in &self.scopes {
            if referrer.starts_with(prefix.as_str())
                && best_scope.is_none_or(|(length, _)| prefix.len() >= length)
            {
                best_scope = Some((prefix.len(), entries.as_slice()));
            }
        }
        if let Some((_, entries)) = best_scope
            && let Some(address) = lookup(entries, specifier)
        {
            return Some(address);
        }
        lookup(&self.imports, specifier)
    }
}

fn is_relative_or_absolute(specifier: &str) -> bool {
    specifier.starts_with('/')
        || specifier.starts_with("./")
        || specifier.starts_with("../")
        || Url::parse(specifier).is_ok()
}

fn parse_entries(
    value: &Value,
    base_url: &str,
    label: &str,
) -> Result<Vec<(String, String)>, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("import map {label} must be an object"))?;
    let base =
        Url::parse(base_url).map_err(|error| format!("invalid import map base URL: {error}"))?;
    let mut entries = Vec::new();
    for (key, value) in object {
        let Some(address) = value.as_str() else {
            return Err(format!(
                "import map {label} value for {key:?} must be a string"
            ));
        };
        let normalized_key = if is_relative_or_absolute(key) {
            match base.join(key) {
                Ok(url) if matches!(url.scheme(), "http" | "https") => url.to_string(),
                _ => continue,
            }
        } else {
            key.clone()
        };
        if let Ok(resolved) = base.join(address)
            && matches!(resolved.scheme(), "http" | "https")
        {
            let prefix_key = normalized_key.ends_with('/');
            if prefix_key && !address.ends_with('/') {
                continue;
            }
            entries.push((normalized_key, resolved.to_string()));
        }
    }
    Ok(entries)
}

fn lookup(entries: &[(String, String)], specifier: &str) -> Option<String> {
    let mut best: Option<(usize, Option<&str>, &str)> = None;
    for (key, address) in entries {
        let prefix = key.ends_with('/') && specifier.starts_with(key.as_str());
        let exact = key == specifier;
        if !exact && !prefix {
            continue;
        }
        let candidate = if exact {
            (specifier.len(), None, address.as_str())
        } else {
            (key.len(), Some(&specifier[key.len()..]), address.as_str())
        };
        if best.is_none_or(|(length, _, _)| candidate.0 >= length) {
            best = Some(candidate);
        }
    }
    best.map(|(_, suffix, address)| match suffix {
        Some(suffix) => format!("{address}{suffix}"),
        None => address.to_owned(),
    })
}
