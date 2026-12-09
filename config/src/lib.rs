use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_BASENAME: &str = "hideui.toml";
pub const DEFAULT_HOTKEY_NAME: &str = "F10";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub key_name: String,
    pub virtual_key: u32,
}

pub fn load_or_create(binary_dir: &Path) -> Result<HotkeyConfig, String> {
    let path = config_path(binary_dir);
    if !path.exists() {
        fs::write(&path, default_config_text()).map_err(|err| {
            format!(
                "Failed to create default config at {}: {err}",
                path.display()
            )
        })?;
    }

    let text = fs::read_to_string(&path)
        .map_err(|err| format!("Failed to read config at {}: {err}", path.display()))?;
    parse_config(&text).map_err(|err| format!("{}: {err}", path.display()))
}

pub fn config_path(binary_dir: &Path) -> PathBuf {
    binary_dir.join(CONFIG_BASENAME)
}

pub fn default_hotkey() -> HotkeyConfig {
    HotkeyConfig {
        key_name: DEFAULT_HOTKEY_NAME.to_string(),
        virtual_key: 0x79,
    }
}

pub fn default_config_text() -> &'static str {
    "# Wartales-HideUI configuration\n\
     # Supported keys: F1-F24, A-Z, 0-9, Home, End, Insert, Delete,\n\
     # PageUp, PageDown, Space, Tab, Escape.\n\
     hotkey = \"F10\"\n"
}

fn parse_config(text: &str) -> Result<HotkeyConfig, String> {
    let mut hotkey_name = None;
    for raw_line in text.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("Invalid config line: {raw_line}"));
        };
        if key.trim().eq_ignore_ascii_case("hotkey") {
            hotkey_name = Some(parse_string_value(value.trim())?);
        }
    }

    let Some(hotkey_name) = hotkey_name else {
        return Err("Missing `hotkey = \"...\"` entry".to_string());
    };
    let normalized = normalize_hotkey_name(&hotkey_name);
    let Some(virtual_key) = parse_virtual_key(&normalized) else {
        return Err(format!(
            "Unsupported hotkey `{hotkey_name}`. Supported keys: F1-F24, A-Z, 0-9, Home, End, Insert, Delete, PageUp, PageDown, Space, Tab, Escape."
        ));
    };

    Ok(HotkeyConfig {
        key_name: normalized,
        virtual_key,
    })
}

fn strip_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or("")
}

fn parse_string_value(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        return Ok(trimmed[1..trimmed.len() - 1].trim().to_string());
    }
    if trimmed.is_empty() {
        return Err("Hotkey value is empty".to_string());
    }
    Ok(trimmed.to_string())
}

fn normalize_hotkey_name(value: &str) -> String {
    let compact: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
        .collect();
    let upper = compact.to_ascii_uppercase();
    match upper.as_str() {
        "PGUP" => "PAGEUP".to_string(),
        "PGDN" => "PAGEDOWN".to_string(),
        "ESC" => "ESCAPE".to_string(),
        other => other.to_string(),
    }
}

fn parse_virtual_key(name: &str) -> Option<u32> {
    if let Some(index) = name
        .strip_prefix('F')
        .and_then(|rest| rest.parse::<u32>().ok())
    {
        if (1..=24).contains(&index) {
            return Some(0x70 + index - 1);
        }
    }

    if name.len() == 1 {
        let byte = name.as_bytes()[0];
        if byte.is_ascii_uppercase() || byte.is_ascii_digit() {
            return Some(byte as u32);
        }
    }

    match name {
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "ESCAPE" => Some(0x1B),
        _ => None,
    }
}
