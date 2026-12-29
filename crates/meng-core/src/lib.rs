//! Meng Core — базовая библиотека движка Meng (этап 1).
//!
//! Что умеет ядро этой версии:
//! - версии и требования к совместимости (`Version`, `VersionReq`);
//! - манифесты модулей формата v1 (`Manifest`, файл `meng.module`);
//! - реестр модулей с проверкой совместимости ДО запуска и жизненным
//!   циклом registered → enabled ⇄ disabled (`ModuleRegistry`);
//! - возможности модулей: модуль получает только явно запрошенные права
//!   (`Capability`, `CapabilitySet`);
//! - кооперативный TaskMang без фоновых потоков (`TaskManager`):
//!   задачи выполняются только когда хост вызывает `tick`;
//! - изолированное хранилище модулей с квотой (`MengEngine::storage_*`);
//! - стабильные коды ошибок с понятными сообщениями (`MengError`).
//!
//! Ядро не имеет внешних зависимостей (только стандартная библиотека Rust),
//! поэтому собирается офлайн и переносится на WebAssembly и Android.
//! Полное описание архитектуры — в `docs/ARCHITECTURE.md` репозитория.
//!
//! # Пример
//!
//! ```
//! use meng_core::{Manifest, MengEngine};
//!
//! let mut engine = MengEngine::new();
//! let manifest = Manifest::parse(
//!     "id = demo\nname = Demo\nversion = 0.1.0\ncore_api = >=0.1.0\ncapabilities = storage.read, storage.write\n",
//! )
//! .unwrap();
//! engine.register_module(manifest).unwrap();
//! engine.enable_module("demo").unwrap();
//! engine.storage_put("demo", "ключ", "значение".as_bytes()).unwrap();
//! assert_eq!(
//!     engine.storage_get("demo", "ключ").unwrap(),
//!     Some("значение".as_bytes().to_vec())
//! );
//! ```

mod capabilities;
mod engine;
mod error;
mod manifest;
mod registry;
mod storage;
mod task;
mod version;

pub use capabilities::{Capability, CapabilitySet};
pub use engine::{EngineInfo, MengEngine};
pub use error::{ErrorCode, MengError, Result};
pub use manifest::{validate_module_id, Manifest};
pub use registry::{ModuleInfo, ModuleRegistry, ModuleState};
pub use task::{TaskId, TaskManager, TaskState, TickReport};
pub use version::{Version, VersionReq};

/// Версия API Meng Core. Меняется по правилам совместимости из
/// `docs/ARCHITECTURE.md` (раздел «Политика версий»).
pub const CORE_API_VERSION: Version = Version::new(0, 1, 0);
