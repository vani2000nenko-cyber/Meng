//! Возможности (capabilities) модулей.
//!
//! Принцип безопасности Meng: модуль получает только те возможности,
//! которые явно перечислены в его манифесте и подтверждены ядром.
//! Никаких «полных прав по умолчанию»: непредъявленная возможность
//! отклоняется ядром с ошибкой [`ErrorCode::CapabilityDenied`].

use crate::{ErrorCode, MengError, Result};
use std::collections::BTreeSet;

/// Возможность, которую модуль может запросить в манифесте.
///
/// Словарь возможностей расширяется только добавлением новых вариантов
/// (это обратно совместимое изменение API). Переименование существующей
/// возможности запрещено: оно сломает все манифесты.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// Чтение данных из собственного хранилища модуля.
    StorageRead,
    /// Запись и удаление данных в собственном хранилище модуля.
    StorageWrite,
    /// Отправка задач в TaskMang от имени модуля.
    TasksSubmit,
}

impl Capability {
    /// Все возможности, известные этой версии ядра.
    pub const ALL: [Capability; 3] = [
        Capability::StorageRead,
        Capability::StorageWrite,
        Capability::TasksSubmit,
    ];

    /// Стабильное имя возможности в манифестах.
    pub const fn as_str(self) -> &'static str {
        match self {
            Capability::StorageRead => "storage.read",
            Capability::StorageWrite => "storage.write",
            Capability::TasksSubmit => "tasks.submit",
        }
    }

    /// Разобрать стабильное имя. Неизвестное имя — ошибка манифеста:
    /// ядро не выдаёт возможности, которых не знает.
    pub fn parse(text: &str) -> Result<Self> {
        match text.trim() {
            "storage.read" => Ok(Capability::StorageRead),
            "storage.write" => Ok(Capability::StorageWrite),
            "tasks.submit" => Ok(Capability::TasksSubmit),
            other => Err(MengError::new(
                ErrorCode::InvalidManifest,
                format!(
                    "неизвестная возможность '{other}'; известные возможности: storage.read, storage.write, tasks.submit"
                ),
            )),
        }
    }
}

impl std::fmt::Display for Capability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Набор предоставленных модулю возможностей.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapabilitySet {
    caps: BTreeSet<Capability>,
}

impl CapabilitySet {
    pub fn new() -> Self {
        CapabilitySet {
            caps: BTreeSet::new(),
        }
    }

    pub fn from_slice(items: &[Capability]) -> Self {
        CapabilitySet {
            caps: items.iter().copied().collect(),
        }
    }

    pub fn contains(&self, capability: Capability) -> bool {
        self.caps.contains(&capability)
    }

    pub fn is_empty(&self) -> bool {
        self.caps.is_empty()
    }

    pub fn len(&self) -> usize {
        self.caps.len()
    }

    /// Итератор по возможностям в стабильном порядке.
    pub fn iter(&self) -> impl Iterator<Item = Capability> + '_ {
        self.caps.iter().copied()
    }

    /// Проверить наличие возможности; при отсутствии — понятная ошибка.
    pub fn require(&self, capability: Capability) -> Result<()> {
        if self.contains(capability) {
            Ok(())
        } else {
            Err(MengError::capability_denied(capability.as_str()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_names_round_trip() {
        for cap in Capability::ALL {
            assert_eq!(Capability::parse(cap.as_str()).unwrap(), cap);
        }
    }

    #[test]
    fn unknown_capability_is_rejected() {
        let err = Capability::parse("system.root").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidManifest);
        assert!(err.message().contains("system.root"));
    }

    #[test]
    fn require_grants_only_declared_capabilities() {
        let set = CapabilitySet::from_slice(&[Capability::StorageRead]);
        assert!(set.require(Capability::StorageRead).is_ok());
        let err = set.require(Capability::StorageWrite).unwrap_err();
        assert_eq!(err.code(), ErrorCode::CapabilityDenied);
        assert!(err.message().contains("storage.write"));
    }
}
