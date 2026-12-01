//! Reads `brand.toml`, the one definition of the product's names.
//!
//! The file is flat `key = "value"` lines with `#` comments. This file uses the
//! standard library only: `build.rs` includes it.

/// Every key the definition must hold.
pub const KEYS: [&str; 18] = [
    "name",
    "short_name",
    "command",
    "crate",
    "id",
    "env_prefix",
    "data_dir",
    "db_file",
    "storage_format",
    "header_prefix",
    "marker",
    "plugin",
    "marketplace",
    "skill",
    "repository",
    "formula",
    "signing_identifier",
    "keychain_service",
];

/// The values of `text`, in file order, or the first problem.
#[allow(dead_code)]
pub fn parse(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut values: Vec<(String, String)> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let place = number + 1;
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("brand.toml line {place}: expected key = \"value\""))?;
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or_else(|| format!("brand.toml line {place}: the value must be in quotes"))?;
        values.push((key.trim().to_owned(), value.to_owned()));
    }
    for key in KEYS {
        if !values.iter().any(|(name, _)| name == key) {
            return Err(format!("brand.toml is missing `{key}`"));
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repository_definition_holds_every_key() {
        let values = parse(include_str!("../brand.toml")).unwrap();
        assert_eq!(values.len(), KEYS.len());
    }

    #[test]
    fn a_missing_key_and_an_unquoted_value_are_reported() {
        assert!(parse("name = \"x\"").unwrap_err().contains("missing"));
        assert!(parse("name = x").unwrap_err().contains("quotes"));
    }
}
