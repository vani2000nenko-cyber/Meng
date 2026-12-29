//! Фасад движка: единая точка входа для хост-приложений.
//!
//! `MengEngine` объединяет реестр модулей, TaskMang и хранилище и
//! проверяет перед каждой операцией модуля три вещи:
//! 1) модуль зарегистрирован;
//! 2) модуль включён;
//! 3) модулю предоставлена нужная возможность (capability).
//! Только после этого операция допускается.

use crate::storage::Storage;
use crate::{
    Capability, CapabilitySet, ErrorCode, Manifest, MengError, ModuleInfo, ModuleRegistry, Result,
    TaskId, TaskManager, TaskState, TickReport, Version,
};
use std::path::Path;

/// Сводная информация об экземпляре движка (для CLI, диагностики, хостов).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineInfo {
    pub core_api_version: Version,
    pub modules_total: usize,
    pub modules_enabled: usize,
    pub tasks_total: usize,
    pub tasks_pending: usize,
    pub storage_bytes: usize,
    /// Квота хранилища одного модуля, байт.
    pub storage_quota_per_module: usize,
}

/// Экземпляр движка Meng.
#[derive(Debug)]
pub struct MengEngine {
    registry: ModuleRegistry,
    tasks: TaskManager,
    storage: Storage,
}

impl Default for MengEngine {
    fn default() -> Self {
        MengEngine::new()
    }
}

impl MengEngine {
    pub fn new() -> Self {
        MengEngine::with_api_version(crate::CORE_API_VERSION)
    }

    /// Экземпляр с явно указанной версией API ядра (для тестов и инструментов).
    pub fn with_api_version(core_api_version: Version) -> Self {
        MengEngine {
            registry: ModuleRegistry::new(core_api_version),
            tasks: TaskManager::new(),
            storage: Storage::new(),
        }
    }

    pub fn core_api_version(&self) -> Version {
        self.registry.core_api_version()
    }

    // ---- Модули -----------------------------------------------------------

    /// Проверить совместимость манифеста с ядром, ничего не регистрируя.
    pub fn check_manifest_compatibility(&self, manifest: &Manifest) -> Result<()> {
        self.registry.check_compatibility(manifest)
    }

    /// Зарегистрировать модуль (с проверкой совместимости до запуска).
    pub fn register_module(&mut self, manifest: Manifest) -> Result<()> {
        self.registry.register(manifest)
    }

    /// Загрузить манифест из файла и зарегистрировать модуль.
    pub fn load_module(&mut self, path: &Path) -> Result<()> {
        let manifest = Manifest::load(path)?;
        self.registry.register(manifest)
    }

    pub fn enable_module(&mut self, id: &str) -> Result<()> {
        self.registry.enable(id)
    }

    pub fn disable_module(&mut self, id: &str) -> Result<()> {
        self.registry.disable(id)
    }

    /// Снять модуль с регистрации и удалить его данные хранилища.
    pub fn unregister_module(&mut self, id: &str) -> Result<()> {
        self.registry.unregister(id)?;
        self.storage.remove_namespace(id);
        Ok(())
    }

    pub fn module_info(&self, id: &str) -> Option<ModuleInfo> {
        self.registry.info(id)
    }

    pub fn modules(&self) -> Vec<ModuleInfo> {
        self.registry.list()
    }

    pub fn is_module_enabled(&self, id: &str) -> bool {
        self.registry.is_enabled(id)
    }

    fn enabled_module_capabilities(&self, module_id: &str) -> Result<CapabilitySet> {
        let manifest = self.registry.require_enabled(module_id)?;
        Ok(manifest.capabilities().clone())
    }

    // ---- Хранилище --------------------------------------------------------

    /// Записать значение в хранилище вызывающего модуля.
    ///
    /// Идентичность модуля передаёт хост; целевое пространство ключей
    /// выбрать нельзя — запись всегда идёт в пространство `module_id`.
    pub fn storage_put(&mut self, module_id: &str, key: &str, value: &[u8]) -> Result<()> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::StorageWrite, module_id)?;
        self.storage.put(module_id, key, value)
    }

    /// Прочитать значение из хранилища вызывающего модуля.
    pub fn storage_get(&self, module_id: &str, key: &str) -> Result<Option<Vec<u8>>> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::StorageRead, module_id)?;
        self.storage.get(module_id, key)
    }

    /// Удалить значение из хранилища вызывающего модуля.
    pub fn storage_delete(&mut self, module_id: &str, key: &str) -> Result<bool> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::StorageWrite, module_id)?;
        self.storage.delete(module_id, key)
    }

    /// Ключи хранилища вызывающего модуля, в стабильном порядке.
    pub fn storage_keys(&self, module_id: &str) -> Result<Vec<String>> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::StorageRead, module_id)?;
        Ok(self.storage.keys(module_id))
    }

    /// Объём данных хранилища вызывающего модуля в байтах.
    pub fn storage_usage(&self, module_id: &str) -> Result<usize> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::StorageRead, module_id)?;
        Ok(self.storage.usage(module_id))
    }

    // ---- Задачи (TaskMang) ------------------------------------------------

    /// Поставить задачу от имени включённого модуля с возможностью `tasks.submit`.
    pub fn submit_task(
        &mut self,
        module_id: &str,
        name: impl Into<String>,
        task: impl FnMut() -> Result<()> + 'static,
    ) -> Result<TaskId> {
        let caps = self.enabled_module_capabilities(module_id)?;
        require_capability(&caps, Capability::TasksSubmit, module_id)?;
        self.tasks.submit(name, task)
    }

    /// Дать движку поработать: выполнить до `max_tasks` ожидающих задач.
    ///
    /// Это единственный способ, которым задачи выполняются: в фоне движок
    /// не работает. Вызывать рекомендуется из цикла кадра/главного цикла хоста.
    pub fn tick_tasks(&mut self, max_tasks: usize) -> TickReport {
        self.tasks.tick(max_tasks)
    }

    pub fn cancel_task(&mut self, id: TaskId) -> Result<()> {
        self.tasks.cancel(id)
    }

    pub fn task_state(&self, id: TaskId) -> Option<TaskState> {
        self.tasks.state(id)
    }

    pub fn task_error(&self, id: TaskId) -> Option<&MengError> {
        self.tasks.error(id)
    }

    // ---- Состояние --------------------------------------------------------

    pub fn info(&self) -> EngineInfo {
        EngineInfo {
            core_api_version: self.core_api_version(),
            modules_total: self.registry.count(),
            modules_enabled: self.registry.enabled_count(),
            tasks_total: self.tasks.total_count(),
            tasks_pending: self.tasks.pending_count(),
            storage_bytes: self.storage.total_usage(),
            storage_quota_per_module: self.storage.quota_per_module(),
        }
    }
}

/// Проверка возможности от имени модуля: ошибка называет модуль и возможность.
fn require_capability(caps: &CapabilitySet, capability: Capability, module_id: &str) -> Result<()> {
    if caps.contains(capability) {
        Ok(())
    } else {
        Err(MengError::new(
            ErrorCode::CapabilityDenied,
            format!(
                "модуль '{module_id}': не предоставлена возможность '{}'",
                capability.as_str()
            ),
        ))
    }
}
