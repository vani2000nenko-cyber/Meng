//! Манифест модуля: файл `meng.module` (формат v1).
//!
//! Формат v1 намеренно прост и не требует внешних библиотек:
//! строки вида `ключ = значение`, комментарии с `#` в начале строки,
//! пустые строки игнорируются. Незнакомые и повторяющиеся ключи — ошибка:
//! молча игнорировать опечатки опасно (модуль мог недополучить возможность
//! или проверку, и это должно быть видно сразу).
//!
//! Пример:
//!
//! ```text
//! # Комментарий
//! id = demo-alpha
//! name = Demo Alpha
//! version = 0.1.0
//! core_api = >=0.1.0, <0.2.0
//! description = Демонстрационный модуль
//! capabilities = storage.read, storage.write, tasks.submit
//! ```

use crate::{Capability, CapabilitySet, ErrorCode, MengError, Result, Version, VersionReq};
use std::path::Path;

/// Проверить идентификатор модуля.
///
/// Правила: 1–64 символа; первый символ — строчная латинская буква;
/// остальные — строчные буквы, цифры, `-` или `_`.
pub fn validate_module_id(id: &str) -> Result<()> {
    let err = |rule: &str| {
        MengError::new(
            ErrorCode::InvalidManifest,
            format!("недопустимый идентификатор модуля '{id}': {rule}"),
        )
    };
    if id.is_empty() {
        return Err(err("идентификатор не должен быть пустым"));
    }
    if id.len() > 64 {
        return Err(err("максимум 64 символа"));
    }
    let mut chars = id.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return Err(err("должен начинаться со строчной латинской буквы")),
    }
    let allowed = |c: &char| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-' || *c == '_';
    if let Some(bad) = chars.find(|c| !allowed(c)) {
        return Err(err(&format!(
            "символ '{bad}' запрещён; допустимы только a-z, 0-9, '-' и '_'"
        )));
    }
    Ok(())
}

/// Манифест модуля после проверки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    id: String,
    name: String,
    version: Version,
    core_api: VersionReq,
    description: String,
    capabilities: CapabilitySet,
}

impl Manifest {
    /// Разобрать текст манифеста (формат v1, см. документацию модуля).
    pub fn parse(text: &str) -> Result<Self> {
        const KNOWN_KEYS: [&str; 6] = [
            "id",
            "name",
            "version",
            "core_api",
            "description",
            "capabilities",
        ];
        let mut fields: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();

        for (index, raw_line) in text.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = match line.split_once('=') {
                Some(pair) => pair,
                None => {
                    return Err(MengError::new(
                        ErrorCode::InvalidManifest,
                        format!(
                            "строка {line_number}: ожидался формат 'ключ = значение', получено: '{line}'"
                        ),
                    ))
                }
            };
            let key = key.trim();
            let mut value = value.trim().to_string();
            if key.is_empty() {
                return Err(MengError::new(
                    ErrorCode::InvalidManifest,
                    format!("строка {line_number}: пустой ключ"),
                ));
            }
            if !KNOWN_KEYS.contains(&key) {
                return Err(MengError::new(
                    ErrorCode::InvalidManifest,
                    format!(
                        "строка {line_number}: неизвестный ключ '{key}'; допустимые ключи: {}",
                        KNOWN_KEYS.join(", ")
                    ),
                ));
            }
            if fields.contains_key(key) {
                return Err(MengError::new(
                    ErrorCode::InvalidManifest,
                    format!("строка {line_number}: ключ '{key}' указан повторно"),
                ));
            }
            // Значения в кавычках поддерживаются для совместимости с будущими редакторами.
            if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
                value = value[1..value.len() - 1].to_string();
            }
            fields.insert(key.to_string(), value);
        }

        let required = |key: &str| -> Result<String> {
            fields.get(key).cloned().ok_or_else(|| {
                MengError::new(
                    ErrorCode::InvalidManifest,
                    format!("отсутствует обязательный ключ манифеста: '{key}'"),
                )
            })
        };

        let id = required("id")?;
        validate_module_id(&id)?;

        let name = required("name")?;
        if name.trim().is_empty() {
            return Err(MengError::invalid_manifest(
                "ключ 'name' не должен быть пустым",
            ));
        }

        let version = Version::parse(&required("version")?)?;
        let core_api = VersionReq::parse(&required("core_api")?)?;
        let description = fields.get("description").cloned().unwrap_or_default();

        let mut caps = Vec::new();
        if let Some(raw_caps) = fields.get("capabilities") {
            for part in raw_caps.split(',') {
                let part = part.trim();
                if !part.is_empty() {
                    caps.push(Capability::parse(part)?);
                }
            }
        }

        Ok(Manifest {
            id,
            name,
            version,
            core_api,
            description,
            capabilities: CapabilitySet::from_slice(&caps),
        })
    }

    /// Прочитать и разобрать манифест из файла.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            MengError::io(format!(
                "не удалось прочитать манифест модуля '{}': {e}",
                path.display()
            ))
        })?;
        Manifest::parse(&text)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> Version {
        self.version
    }

    pub fn core_api(&self) -> &VersionReq {
        &self.core_api
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "\
# Пример
id = demo-alpha
name = Demo Alpha
version = 0.1.0
core_api = >=0.1.0, <0.2.0
description = Демонстрационный модуль
capabilities = storage.read, storage.write, tasks.submit
";

    #[test]
    fn parses_full_manifest() {
        let m = Manifest::parse(GOOD).unwrap();
        assert_eq!(m.id(), "demo-alpha");
        assert_eq!(m.name(), "Demo Alpha");
        assert_eq!(m.version(), Version::new(0, 1, 0));
        assert!(m.core_api().matches(Version::new(0, 1, 0)));
        assert_eq!(m.description(), "Демонстрационный модуль");
        assert_eq!(m.capabilities().len(), 3);
        assert!(m.capabilities().contains(Capability::StorageWrite));
    }

    #[test]
    fn minimal_manifest_has_defaults() {
        let m = Manifest::parse("id = mini\nname = Mini\nversion = 1.0.0\ncore_api = >=0.1.0\n").unwrap();
        assert_eq!(m.description(), "");
        assert!(m.capabilities().is_empty());
    }

    #[test]
    fn rejects_missing_required_key() {
        let err = Manifest::parse("id = mini\nversion = 1.0.0\ncore_api = >=0.1.0\n").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidManifest);
        assert!(err.message().contains("name"));
    }

    #[test]
    fn rejects_unknown_and_duplicate_keys() {
        let unknown = Manifest::parse("id = mini\nname = M\nversion = 1.0.0\ncore_api = >=0.1.0\nroot = true\n").unwrap_err();
        assert_eq!(unknown.code(), ErrorCode::InvalidManifest);
        assert!(unknown.message().contains("root"));

        let duplicate = Manifest::parse("id = mini\nid = other\nname = M\nversion = 1.0.0\ncore_api = >=0.1.0\n").unwrap_err();
        assert_eq!(duplicate.code(), ErrorCode::InvalidManifest);
        assert!(duplicate.message().contains("повторно"));
    }

    #[test]
    fn rejects_bad_id_and_unknown_capability() {
        for bad_id in ["Demo", "1abc", "a b", "a.b", ""] {
            let text = format!("id = {bad_id}\nname = M\nversion = 1.0.0\ncore_api = >=0.1.0\n");
            let err = Manifest::parse(&text).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidManifest, "id: {bad_id:?}");
        }
        let text = "id = mini\nname = M\nversion = 1.0.0\ncore_api = >=0.1.0\ncapabilities = system.root\n";
        let err = Manifest::parse(text).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidManifest);
    }

    #[test]
    fn rejects_line_without_equals() {
        let err = Manifest::parse("id = mini\nпросто текст\n").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidManifest);
        assert!(err.message().contains("строка 2"));
    }
}
