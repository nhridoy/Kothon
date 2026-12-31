//! Reads the local `.env` toggle for premium gating at build time.
//! `KOTOVOX_PREMIUM_ENABLED=false` turns off premium gating and the Upgrade tab.
//! The real process environment overrides `.env` when it is set.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn find_project_root() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").ok()?);
    manifest_dir
        .ancestors()
        .find(|dir| dir.join("nsh.json").is_file())
        .map(Path::to_path_buf)
}

fn read_dotenv_value(path: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        let cleaned = value
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn parse_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn main() {
    let key = "KOTOVOX_PREMIUM_ENABLED";
    println!("cargo:rerun-if-env-changed={key}");

    let mut value = env::var(key).ok();
    if let Some(root) = find_project_root() {
        let dotenv = root.join(".env");
        println!("cargo:rerun-if-changed={}", dotenv.display());
        if value.is_none() {
            value = read_dotenv_value(&dotenv, key);
        }
    }

    let enabled = value.as_deref().and_then(parse_flag).unwrap_or(true);
    println!("cargo:rustc-env={key}={}", if enabled { "true" } else { "false" });
}
