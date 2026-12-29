//! Хранилище модулей (Meng Storage, этап 1 — в памяти).
//!
//! Изоляция: у каждого модуля собственное пространство ключей. Методы
//! хранилища всегда принимают идентификатор вызывающего модуля, и ядро
//! никогда не принимает «целевое» пространство от вызывающего кода:
//! модуль не может обратиться к данным другого модуля в принципе.
//!
//! Ограничение этапа 1: хранилище энергозависимое (данные живут, пока жив
//! экземпляр движка) и без персистентности на диск. Файловый бэкенд —
//! следующий шаг Storage (см. docs/ROADMAP.md); интерфейс при этом
//! не изменится.

use crate::{MengError, Result};
use std::collections::BTreeMap;

/// Квота хранилища одного модуля по умолчанию: 1 МиБ.
pub const DEFAULT_MODULE_QUOTA_BYTES: usize = 1024 * 1024;

/// Максимальная длина ключа хранилища в байтах.
const MAX_KEY_BYTES: usize = 256;

#[derive(Debug, Clone)]
pub struct Storage {
    namespaces: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    quota_per_module: usize,
}

fn validate_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(MengError::invalid_argument(
            "ключ хранилища не должен быть пустым",
        ));
    }
    if key.len() > MAX_KEY_BYTES {
        return Err(MengError::invalid_argument(format!(
            "ключ хранилища слишком длинный: {} байт (максимум {MAX_KEY_BYTES})",
            key.len()
        )));
    }
    Ok(())
}

fn entry_size(key: &str, value: &[u8]) -> usize {
    key.len() + value.len()
}

impl Storage {
    pub fn new() -> Self {
        Storage::with_quota(DEFAULT_MODULE_QUOTA_BYTES)
    }

    pub fn with_quota(quota_per_module: usize) -> Self {
        Storage {
            namespaces: BTreeMap::new(),
            quota_per_module,
        }
    }

    pub fn quota_per_module(&self) -> usize {
        self.quota_per_module
    }

    /// Объём данных модуля в байтах (ключи + значения).
    pub(crate) fn usage(&self, module_id: &str) -> usize {
        match self.namespaces.get(module_id) {
            Some(ns) => ns.iter().map(|(k, v)| entry_size(k, v)).sum(),
            None => 0,
        }
    }

    pub(crate) fn total_usage(&self) -> usize {
        self.namespaces.keys().map(|id| self.usage(id)).sum()
    }

    pub(crate) fn put(&mut self, module_id: &str, key: &str, value: &[u8]) -> Result<()> {
        validate_key(key)?;
        let namespace = self.namespaces.entry(module_id.to_string()).or_default();
        let old_size = namespace.get(key).map(|v| entry_size(key, v)).unwrap_or(0);
        let current = namespace.iter().map(|(k, v)| entry_size(k, v)).sum::<usize>();
        let projected = current - old_size + entry_size(key, value);
        if projected > self.quota_per_module {
            return Err(MengError::storage_quota_exceeded(format!(
                "превышена квота хранилища модуля '{module_id}': требуется {projected} байт, доступно {} байт",
                self.quota_per_module
            )));
        }
        namespace.insert(key.to_string(), value.to_vec());
        Ok(())
    }

    pub(crate) fn get(&self, module_id: &str, key: &str) -> Result<Option<Vec<u8>>> {
        validate_key(key)?;
        Ok(self
            .namespaces
            .get(module_id)
            .and_then(|ns| ns.get(key))
            .cloned())
    }

    pub(crate) fn delete(&mut self, module_id: &str, key: &str) -> Result<bool> {
        validate_key(key)?;
        Ok(match self.namespaces.get_mut(module_id) {
            Some(ns) => ns.remove(key).is_some(),
            None => false,
        })
    }

    /// Ключи модуля в стабильном порядке.
    pub(crate) fn keys(&self, module_id: &str) -> Vec<String> {
        match self.namespaces.get(module_id) {
            Some(ns) => ns.keys().cloned().collect(),
            None => Vec::new(),
        }
    }

    /// Удалить все данные модуля (при снятии его с регистрации).
    pub(crate) fn remove_namespace(&mut self, module_id: &str) {
        self.namespaces.remove(module_id);
    }
}

impl Default for Storage {
    fn default() -> Self {
        Storage::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    #[test]
    fn namespaces_are_isolated() {
        let mut s = Storage::new();
        s.put("alpha", "key", b"from-alpha").unwrap();
        s.put("beta", "key", b"from-beta").unwrap();
        assert_eq!(s.get("alpha", "key").unwrap().unwrap(), b"from-alpha");
        assert_eq!(s.get("beta", "key").unwrap().unwrap(), b"from-beta");
        // Модуль, которого не существует в хранилище, не видит чужих ключей.
        assert_eq!(s.get("gamma", "key").unwrap(), None);
        assert!(s.keys("gamma").is_empty());
    }

    #[test]
    fn quota_is_enforced_on_put() {
        let mut s = Storage::with_quota(10);
        s.put("alpha", "k", b"12345").unwrap(); // 1 + 5 = 6 байт
        let err = s.put("alpha", "k2", b"12345").unwrap_err(); // ещё 7 -> 13 > 10
        assert_eq!(err.code(), ErrorCode::StorageQuotaExceeded);
        // Перезапись того же ключа в пределах квоты разрешена.
        s.put("alpha", "k", b"123456789").unwrap(); // 1 + 9 = 10
        assert_eq!(s.usage("alpha"), 10);
        // Квота другого модуля не затронута.
        s.put("beta", "k2", b"12345").unwrap();
    }

    #[test]
    fn keys_are_sorted_and_delete_works() {
        let mut s = Storage::new();
        s.put("alpha", "b", b"2").unwrap();
        s.put("alpha", "a", b"1").unwrap();
        assert_eq!(s.keys("alpha"), vec!["a".to_string(), "b".to_string()]);
        assert!(s.delete("alpha", "a").unwrap());
        assert!(!s.delete("alpha", "a").unwrap());
        assert_eq!(s.get("alpha", "a").unwrap(), None);
    }

    #[test]
    fn invalid_keys_are_rejected() {
        let mut s = Storage::new();
        assert_eq!(
            s.put("alpha", "", b"x").unwrap_err().code(),
            ErrorCode::InvalidArgument
        );
        let long_key = "x".repeat(257);
        assert_eq!(
            s.get("alpha", &long_key).unwrap_err().code(),
            ErrorCode::InvalidArgument
        );
    }
}
