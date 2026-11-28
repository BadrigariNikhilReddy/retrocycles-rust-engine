//! Typed settings and callbacks applied in configuration order.

use crate::config::ConfigProgram;
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Integer(i64),
    Real(f32),
    Boolean(bool),
    Text(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingError {
    pub name: String,
    pub value: String,
    pub message: String,
}

impl fmt::Display for SettingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.name, self.value, self.message)
    }
}

impl std::error::Error for SettingError {}

pub type SettingCallback = Box<dyn FnMut(&SettingValue) -> Result<(), String>>;

struct Entry {
    value: SettingValue,
    callback: Option<SettingCallback>,
}

#[derive(Default)]
pub struct SettingRegistry {
    entries: HashMap<String, Entry>,
}

impl SettingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        name: impl Into<String>,
        default: SettingValue,
        callback: Option<SettingCallback>,
    ) {
        self.entries.insert(
            name.into().to_ascii_uppercase(),
            Entry {
                value: default,
                callback,
            },
        );
    }

    pub fn value(&self, name: &str) -> Option<&SettingValue> {
        self.entries
            .get(&name.to_ascii_uppercase())
            .map(|entry| &entry.value)
    }

    pub fn apply_program(&mut self, config: &ConfigProgram) -> Result<(), Vec<SettingError>> {
        let mut errors = Vec::new();
        for directive in config.directives() {
            let key = directive.name.to_ascii_uppercase();
            let Some(entry) = self.entries.get_mut(&key) else {
                continue;
            };
            let parsed = match parse_like(&entry.value, &directive.value) {
                Ok(value) => value,
                Err(message) => {
                    errors.push(SettingError {
                        name: key,
                        value: directive.value.clone(),
                        message,
                    });
                    continue;
                }
            };
            if let Some(callback) = entry.callback.as_mut() {
                if let Err(message) = callback(&parsed) {
                    errors.push(SettingError {
                        name: key,
                        value: directive.value.clone(),
                        message,
                    });
                    continue;
                }
            }
            entry.value = parsed;
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn parse_like(default: &SettingValue, raw: &str) -> Result<SettingValue, String> {
    let token = raw
        .split_whitespace()
        .next()
        .ok_or_else(|| "missing value".to_owned())?;
    match default {
        SettingValue::Integer(_) => token
            .parse()
            .map(SettingValue::Integer)
            .map_err(|_| "invalid integer".to_owned()),
        SettingValue::Real(_) => token
            .parse()
            .map(SettingValue::Real)
            .map_err(|_| "invalid real".to_owned()),
        SettingValue::Boolean(_) => match token.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(SettingValue::Boolean(true)),
            "0" | "false" | "no" | "off" => Ok(SettingValue::Boolean(false)),
            _ => Err("invalid boolean".to_owned()),
        },
        SettingValue::Text(_) => Ok(SettingValue::Text(raw.trim_matches('"').to_owned())),
    }
}
