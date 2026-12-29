//! Интеграционные тесты Meng Core: публичный API целиком.
//!
//! Проверяются именно свойства из архитектуры:
//! - несовместимый модуль не запускается;
//! - отключённый модуль не может пользоваться хранилищем и задачами,
//!   а остальные модули продолжают работать;
//! - модуль без возможности не получает её «по умолчанию»;
//! - хранилища модулей изолированы.

use meng_core::{ErrorCode, Manifest, MengEngine, TaskState, Version};

fn manifest_text(id: &str, core_api: &str, capabilities: &str) -> String {
    format!(
        "id = {id}\nname = Модуль {id}\nversion = 0.1.0\ncore_api = {core_api}\ncapabilities = {capabilities}\n"
    )
}

fn engine_with_alpha_and_beta() -> MengEngine {
    let mut engine = MengEngine::new();
    engine
        .register_module(
            Manifest::parse(&manifest_text(
                "alpha",
                ">=0.1.0, <0.2.0",
                "storage.read, storage.write, tasks.submit",
            ))
            .unwrap(),
        )
        .unwrap();
    // Бета умеет только читать и отправлять задачи: писать ей запрещено манифестом.
    engine
        .register_module(
            Manifest::parse(&manifest_text("beta", ">=0.1.0, <0.2.0", "storage.read, tasks.submit"))
                .unwrap(),
        )
        .unwrap();
    engine.enable_module("alpha").unwrap();
    engine.enable_module("beta").unwrap();
    engine
}

#[test]
fn full_happy_path_register_enable_store_and_task() {
    let mut engine = engine_with_alpha_and_beta();

    engine.storage_put("alpha", "привет", "мир".as_bytes()).unwrap();
    assert_eq!(
        engine.storage_get("alpha", "привет").unwrap(),
        Some("мир".as_bytes().to_vec())
    );
    assert_eq!(engine.storage_keys("alpha").unwrap(), vec!["привет".to_string()]);

    let task_id = engine
        .submit_task("alpha", "первая задача", || Ok(()))
        .unwrap();
    assert_eq!(engine.task_state(task_id), Some(TaskState::Pending));
    let report = engine.tick_tasks(10);
    assert_eq!(report.completed, 1);
    assert_eq!(engine.task_state(task_id), Some(TaskState::Completed));

    let info = engine.info();
    assert_eq!(info.core_api_version, Version::new(0, 1, 0));
    assert_eq!(info.modules_total, 2);
    assert_eq!(info.modules_enabled, 2);
    assert!(info.storage_bytes > 0);
}

#[test]
fn storage_is_isolated_between_modules() {
    let mut engine = engine_with_alpha_and_beta();
    engine.storage_put("alpha", "общий-ключ", "данные alpha".as_bytes()).unwrap();
    // Бета зарегистрирована и включена, но видит только своё пространство.
    assert_eq!(engine.storage_get("beta", "общий-ключ").unwrap(), None);
    assert!(engine.storage_keys("beta").unwrap().is_empty());
}

#[test]
fn module_without_capability_cannot_write() {
    let mut engine = engine_with_alpha_and_beta();
    let err = engine.storage_put("beta", "ключ", "значение".as_bytes()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::CapabilityDenied);
    assert!(err.message().contains("storage.write"));
    assert!(err.message().contains("beta"));
    // А чтение у беты разрешено: отказ только на запрошенной операции.
    assert_eq!(engine.storage_get("beta", "ключ").unwrap(), None);
}

#[test]
fn disabled_module_cannot_work_but_others_can() {
    let mut engine = engine_with_alpha_and_beta();
    engine.storage_put("alpha", "ключ", "значение".as_bytes()).unwrap();

    engine.disable_module("alpha").unwrap();
    assert_eq!(
        engine.storage_get("alpha", "ключ").unwrap_err().code(),
        ErrorCode::ModuleDisabled
    );
    assert_eq!(
        engine
            .storage_put("alpha", "ключ", "новое".as_bytes())
            .unwrap_err()
            .code(),
        ErrorCode::ModuleDisabled
    );
    assert_eq!(
        engine.submit_task("alpha", "задача", || Ok(())).unwrap_err().code(),
        ErrorCode::ModuleDisabled
    );

    // Отключение alpha никак не повредило beta.
    assert_eq!(engine.storage_get("beta", "ключ").unwrap(), None);
    let report = engine.tick_tasks(10);
    assert_eq!(report.executed, 0);
}

#[test]
fn incompatible_module_is_refused_before_start() {
    let mut engine = MengEngine::new();
    let manifest =
        Manifest::parse(&manifest_text("future", ">=2.0.0", "storage.read")).unwrap();
    let err = engine.register_module(manifest).unwrap_err();
    assert_eq!(err.code(), ErrorCode::IncompatibleVersion);
    assert!(engine.module_info("future").is_none());
}

#[test]
fn unregistering_module_removes_its_storage() {
    let mut engine = engine_with_alpha_and_beta();
    engine.storage_put("alpha", "ключ", "значение".as_bytes()).unwrap();
    engine.disable_module("alpha").unwrap();
    engine.unregister_module("alpha").unwrap();

    // После повторной регистрации данные не «воскресают».
    engine
        .register_module(
            Manifest::parse(&manifest_text(
                "alpha",
                ">=0.1.0",
                "storage.read, storage.write",
            ))
            .unwrap(),
        )
        .unwrap();
    engine.enable_module("alpha").unwrap();
    assert_eq!(engine.storage_get("alpha", "ключ").unwrap(), None);
}

#[test]
fn errors_carry_stable_codes_in_display_form() {
    let mut engine = MengEngine::new();
    let err = engine.enable_module("нет-такого").unwrap_err();
    assert_eq!(err.code(), ErrorCode::NotFound);
    let shown = err.to_string();
    assert!(shown.starts_with("MENG-1003: "), "фактический вид: {shown}");
}
