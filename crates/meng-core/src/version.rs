//! Версии и требования к версиям.
//!
//! Версия ядра и версии модулей проверяются ДО запуска модуля:
//! модуль сначала разбирает манифест, затем сверяет требование `core_api`
//! с фактической версией API ядра. Несовместимый модуль не регистрируется.

use crate::{ErrorCode, MengError, Result};
use std::fmt;

/// Версия формата `major.minor.patch` (семантическая, без суффиксов).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Version {
            major,
            minor,
            patch,
        }
    }

    pub const fn major(self) -> u32 {
        self.major
    }

    pub const fn minor(self) -> u32 {
        self.minor
    }

    pub const fn patch(self) -> u32 {
        self.patch
    }

    /// Разобрать строку вида `"1.2.3"`.
    ///
    /// Строго: ровно три части, каждая — целое неотрицательное число без знака.
    /// Ошибка — [`ErrorCode::VersionParse`] с исходной строкой в сообщении.
    pub fn parse(text: &str) -> Result<Self> {
        let trimmed = text.trim();
        let err = || {
            MengError::new(
                ErrorCode::VersionParse,
                format!("ожидалась версия формата X.Y.Z, получено: '{text}'"),
            )
        };
        let mut parts = trimmed.split('.');
        let mut numbers = [0u32; 3];
        for slot in numbers.iter_mut() {
            let part = parts.next().ok_or_else(err)?;
            if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(err());
            }
            *slot = part.parse::<u32>().map_err(|_| err())?;
        }
        if parts.next().is_some() {
            return Err(err());
        }
        Ok(Version::new(numbers[0], numbers[1], numbers[2]))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comparator {
    Equal,
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
}

impl Comparator {
    fn satisfied_by(self, version: Version, required: Version) -> bool {
        match self {
            Comparator::Equal => version == required,
            Comparator::Greater => version > required,
            Comparator::GreaterOrEqual => version >= required,
            Comparator::Less => version < required,
            Comparator::LessOrEqual => version <= required,
        }
    }
}

/// Требование к версии, например `">=0.1.0, <0.2.0"`.
///
/// Допустимы условия через запятую: `==`, `>`, `>=`, `<`, `<=`
/// (одиночный `=` трактуется как `==`). Все условия должны выполняться.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionReq {
    raw: String,
    comparators: Vec<(Comparator, Version)>,
}

impl VersionReq {
    pub fn parse(text: &str) -> Result<Self> {
        let trimmed = text.trim();
        let err = || {
            MengError::new(
                ErrorCode::VersionParse,
                format!(
                    "ожидалось требование версии вида \">=0.1.0, <0.2.0\", получено: '{text}'"
                ),
            )
        };
        if trimmed.is_empty() {
            return Err(err());
        }
        let mut comparators = Vec::new();
        for raw_part in trimmed.split(',') {
            let part = raw_part.trim();
            if part.is_empty() {
                return Err(err());
            }
            let (comparator, version_text) = if let Some(v) = part.strip_prefix(">=") {
                (Comparator::GreaterOrEqual, v)
            } else if let Some(v) = part.strip_prefix("<=") {
                (Comparator::LessOrEqual, v)
            } else if let Some(v) = part.strip_prefix("==") {
                (Comparator::Equal, v)
            } else if let Some(v) = part.strip_prefix('>') {
                (Comparator::Greater, v)
            } else if let Some(v) = part.strip_prefix('<') {
                (Comparator::Less, v)
            } else if let Some(v) = part.strip_prefix('=') {
                (Comparator::Equal, v)
            } else {
                return Err(err());
            };
            let version = Version::parse(version_text.trim()).map_err(|_| err())?;
            comparators.push((comparator, version));
        }
        Ok(VersionReq {
            raw: trimmed.to_string(),
            comparators,
        })
    }

    /// Выполняются ли все условия для заданной версии.
    pub fn matches(&self, version: Version) -> bool {
        self.comparators
            .iter()
            .all(|(cmp, required)| cmp.satisfied_by(version, *required))
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parses_and_compares() {
        let v = Version::parse("1.2.3").unwrap();
        assert_eq!(v, Version::new(1, 2, 3));
        assert_eq!(v.to_string(), "1.2.3");
        assert!(Version::new(0, 2, 0) > Version::new(0, 1, 9));
        assert!(Version::new(1, 0, 0) > Version::new(0, 99, 99));
    }

    #[test]
    fn version_rejects_malformed_input() {
        for bad in ["", "1.2", "1.2.3.4", "1..3", "a.b.c", "-1.0.0", "1.0.0 ", " 1.0.0x"] {
            // Пробелы по краям допустимы только у корректных версий, поэтому
            // "1.0.0 " проверяем отдельно ниже как валидную.
            if bad == "1.0.0 " {
                continue;
            }
            let err = Version::parse(bad).unwrap_err();
            assert_eq!(err.code(), ErrorCode::VersionParse, "вход: {bad:?}");
        }
        assert_eq!(Version::parse(" 1.0.0 ").unwrap(), Version::new(1, 0, 0));
    }

    #[test]
    fn version_req_matches_all_comparators() {
        let req = VersionReq::parse(">=0.1.0, <0.2.0").unwrap();
        assert!(req.matches(Version::new(0, 1, 0)));
        assert!(req.matches(Version::new(0, 1, 15)));
        assert!(!req.matches(Version::new(0, 0, 9)));
        assert!(!req.matches(Version::new(0, 2, 0)));
        assert_eq!(req.to_string(), ">=0.1.0, <0.2.0");

        let exact = VersionReq::parse("==1.2.3").unwrap();
        assert!(exact.matches(Version::new(1, 2, 3)));
        assert!(!exact.matches(Version::new(1, 2, 4)));
    }

    #[test]
    fn version_req_rejects_malformed_input() {
        for bad in ["", "0.1.0", ">=0.1", "=>0.1.0", ">=0.1.0,", ",<0.2.0"] {
            let err = VersionReq::parse(bad).unwrap_err();
            assert_eq!(err.code(), ErrorCode::VersionParse, "вход: {bad:?}");
        }
    }
}
