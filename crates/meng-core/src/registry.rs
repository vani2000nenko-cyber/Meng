//! Реестр модулей: жизненный цикл и проверка совместимости до запуска.
//!
//! Правила этапа 1 (подробно — в `docs/MODULE_DEVELOPMENT.md`):
//! - при регистрации проверяется, что требование модуля к версии ядра
//!   (`core_api`) выполняется для текущей версии ядра; несовместимый
//!   модуль не регистрируется;
//! - отключение модуля не затрагивает остальные: операции одного модуля
//!   не могут изменить состояние другого;
//! - включённый модуль нельзя удалить: сначала нужно отключить.

use crate::{CapabilitySet, ErrorCode, Manifest, MengError, Result, Version};
use std::collections::BTreeMap;
use std::fmt;

/// Состояние модуля в реестре.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleState {
    /// Зарегистрирован, но ещё не запущен.
    Registered,
    /// Включён: может пользоваться хранилищем и задачами.
    Enabled,
    /// Отключён: операции модуля запрещены, остальные модули не затронуты.
    Disabled,
}

impl ModuleState {
    /// Стабильное текстовое имя состояния (для CLI и логов).
    pub const fn as_str(self) -> &'static str {
        match self {
            ModuleState::Registered => "registered",
            ModuleState::Enabled => "enabled",
            ModuleState::Disabled => "disabled",
        }
    }
}

impl fmt::Display for ModuleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Краткая информация о модуле (не заимствует содержимое реестра).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    id: String,
    name: String,
    version: Version,
    state: ModuleState,
    capabilities: CapabilitySet,
}

impl ModuleInfo {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> Version {
        self.version
    }

    pub fn state(&self) -> ModuleState {
        self.state
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }
}

#[derive(Debug)]
struct ModuleRecord {
    manifest: Manifest,
    state: ModuleState,
}

/// Реестр модулей одного экземпляра ядра.
#[derive(Debug)]
pub struct ModuleRegistry {
    core_api_version: Version,
    modules: BTreeMap<String, ModuleRecord>,
}

impl ModuleRegistry {
    pub fn new(core_api_version: Version) -> Self {
        ModuleRegistry {
            core_api_version,
            modules: BTreeMap::new(),
        }
    }

    pub fn core_api_version(&self) -> Version {
        self.core_api_version
    }

    /// Проверить совместимость манифеста с этой версией ядра.
    ///
    /// Это та же проверка, что выполняется при регистрации; вынесена
    /// отдельно для инструментов проверки (например, `meng check`).
    pub fn check_compatibility(&self, manifest: &Manifest) -> Result<()> {
        if manifest.core_api().matches(self.core_api_version) {
            Ok(())
        } else {
            Err(MengError::new(
                ErrorCode::IncompatibleVersion,
                format!(
                    "модуль '{}' требует ядро API {}, а текущая версия ядра — {}",
                    manifest.id(),
                    manifest.core_api(),
                    self.core_api_version
                ),
            ))
        }
    }

    /// Зарегистрировать модуль (проверка совместимости — до запуска).
    pub fn register(&mut self, manifest: Manifest) -> Result<()> {
        let id = manifest.id().to_string();
        if self.modules.contains_key(&id) {
            return Err(MengError::duplicate_id(format!(
                "модуль '{id}' уже зарегистрирован"
            )));
        }
        self.check_compatibility(&manifest)?;
        self.modules.insert(
            id,
            ModuleRecord {
                manifest,
                state: ModuleState::Registered,
            },
        );
        Ok(())
    }

    fn record_mut(&mut self, id: &str) -> Result<&mut ModuleRecord> {
        self.modules.get_mut(id).ok_or_else(|| {
            MengError::not_found(format!("модуль '{id}' не зарегистрирован"))
        })
    }

    /// Включить модуль. Повторное включение — ошибка состояния.
    pub fn enable(&mut self, id: &str) -> Result<()> {
        // Совместимость перепроверяется при включении: защита от изменения
        // условий между регистрацией и запуском. (Существование модуля
        // подтвердит record_mut ниже с ошибкой NotFound.)
        if let Some(existing) = self.modules.get(id) {
            self.check_compatibility(&existing.manifest)?;
        }
        let record = self.record_mut(id)?;
        match record.state {
            ModuleState::Enabled => Err(MengError::invalid_state(format!(
                "модуль '{id}' уже включён"
            ))),
            ModuleState::Registered | ModuleState::Disabled => {
                record.state = ModuleState::Enabled;
                Ok(())
            }
        }
    }

    /// Отключить модуль. Остальные модули при этом не затрагиваются.
    pub fn disable(&mut self, id: &str) -> Result<()> {
        let record = self.record_mut(id)?;
        match record.state {
            ModuleState::Enabled => {
                record.state = ModuleState::Disabled;
                Ok(())
            }
            ModuleState::Disabled => Err(MengError::invalid_state(format!(
                "модуль '{id}' уже отключён"
            ))),
            ModuleState::Registered => Err(MengError::invalid_state(format!(
                "модуль '{id}' ещё не включён; отключать нечего"
            ))),
        }
    }

    /// Удалить модуль из реестра. Включённый модуль сначала отключают.
    pub fn unregister(&mut self, id: &str) -> Result<()> {
        let record = self.record_mut(id)?;
        if record.state == ModuleState::Enabled {
            return Err(MengError::invalid_state(format!(
                "модуль '{id}' включён; сначала отключите его, затем удаляйте"
            )));
        }
        self.modules.remove(id);
        Ok(())
    }

    /// Информация о модуле, если он зарегистрирован.
    pub fn info(&self, id: &str) -> Option<ModuleInfo> {
        self.modules.get(id).map(|record| ModuleInfo {
            id: record.manifest.id().to_string(),
            name: record.manifest.name().to_string(),
            version: record.manifest.version(),
            state: record.state,
            capabilities: record.manifest.capabilities().clone(),
        })
    }

    /// Манифест зарегистрированного модуля.
    pub fn manifest(&self, id: &str) -> Option<&Manifest> {
        self.modules.get(id).map(|record| &record.manifest)
    }

    /// Все модули в порядке идентификаторов (стабильный порядок выдачи).
    pub fn list(&self) -> Vec<ModuleInfo> {
        self.modules.keys().filter_map(|id| self.info(id)).collect()
    }

    pub fn count(&self) -> usize {
        self.modules.len()
    }

    pub fn enabled_count(&self) -> usize {
        self.modules
            .values()
            .filter(|r| r.state == ModuleState::Enabled)
            .count()
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        matches!(self.modules.get(id), Some(r) if r.state == ModuleState::Enabled)
    }

    /// Манифест включённого модуля или ошибка, объясняющая причину отказа.
    pub fn require_enabled(&self, id: &str) -> Result<&Manifest> {
        let record = self.modules.get(id).ok_or_else(|| {
            MengError::not_found(format!("модуль '{id}' не зарегистрирован"))
        })?;
        match record.state {
            ModuleState::Enabled => Ok(&record.manifest),
            other => Err(MengError::module_disabled(format!(
                "модуль '{id}' не включён (состояние: {other}); операция недоступна"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VersionReq;

    fn manifest(id: &str, core_api: &str) -> Manifest {
        Manifest::parse(&format!(
            "id = {id}\nname = Test\nversion = 0.1.0\ncore_api = {core_api}\ncapabilities = storage.read, storage.write\n"
        ))
        .unwrap()
    }

    #[test]
    fn register_enable_disable_lifecycle() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        reg.register(manifest("alpha", ">=0.1.0, <0.2.0")).unwrap();
        assert_eq!(reg.info("alpha").unwrap().state(), ModuleState::Registered);
        assert!(!reg.is_enabled("alpha"));

        reg.enable("alpha").unwrap();
        assert!(reg.is_enabled("alpha"));
        assert_eq!(reg.enabled_count(), 1);

        // Повторное включение — честная ошибка состояния, а не молчаливый успех.
        let err = reg.enable("alpha").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidState);

        reg.disable("alpha").unwrap();
        assert_eq!(reg.info("alpha").unwrap().state(), ModuleState::Disabled);
        let err = reg.disable("alpha").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidState);

        reg.unregister("alpha").unwrap();
        assert_eq!(reg.count(), 0);
    }

    #[test]
    fn incompatible_module_is_not_registered() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        let err = reg.register(manifest("future", ">=9.0.0")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::IncompatibleVersion);
        assert!(err.message().contains("future"));
        assert_eq!(reg.count(), 0);
    }

    #[test]
    fn duplicate_registration_is_rejected() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        reg.register(manifest("alpha", ">=0.1.0")).unwrap();
        let err = reg.register(manifest("alpha", ">=0.1.0")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::DuplicateId);
    }

    #[test]
    fn enabled_module_cannot_be_unregistered() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        reg.register(manifest("alpha", ">=0.1.0")).unwrap();
        reg.enable("alpha").unwrap();
        let err = reg.unregister("alpha").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidState);
        assert!(err.message().contains("отключите"));
    }

    #[test]
    fn unknown_module_operations_report_not_found() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        assert_eq!(reg.enable("ghost").unwrap_err().code(), ErrorCode::NotFound);
        assert_eq!(reg.require_enabled("ghost").unwrap_err().code(), ErrorCode::NotFound);
        assert!(reg.info("ghost").is_none());
    }

    #[test]
    fn disabling_one_module_does_not_affect_another() {
        let mut reg = ModuleRegistry::new(Version::new(0, 1, 0));
        reg.register(manifest("alpha", ">=0.1.0")).unwrap();
        reg.register(manifest("beta", ">=0.1.0")).unwrap();
        reg.enable("alpha").unwrap();
        reg.enable("beta").unwrap();
        reg.disable("alpha").unwrap();
        assert!(reg.is_enabled("beta"));
        assert_eq!(
            reg.require_enabled("alpha").unwrap_err().code(),
            ErrorCode::ModuleDisabled
        );
        assert!(reg.require_enabled("beta").is_ok());
    }

    #[test]
    fn version_req_from_manifest_is_the_parsed_one() {
        let m = manifest("alpha", ">=0.1.0, <0.2.0");
        assert_eq!(m.core_api(), &VersionReq::parse(">=0.1.0, <0.2.0").unwrap());
    }
}
