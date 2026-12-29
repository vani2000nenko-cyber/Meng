//! Meng CLI — командная строка движка.
//!
//! Команды:
//! - `meng version`     — версия Meng Core и API;
//! - `meng check <файл>` — проверить манифест модуля и его совместимость с ядром;
//! - `meng demo`        — короткая живая демонстрация ядра (модули, хранилище, задачи);
//! - `meng help`        — справка.
//!
//! Коды завершения: 0 — успех; 1 — ошибка Meng (код `MENG-…` напечатан);
//! 2 — ошибка использования (неверные аргументы).

use meng_core::{Manifest, MengEngine, CORE_API_VERSION};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

const HELP: &str = "\
Meng — командная строка движка (этап 1: ядро и проверка совместимости)

Использование:
  meng version            Версия Meng Core
  meng check <файл>       Проверить манифест модуля (совместимость с ядром)
  meng demo               Живая демонстрация: модули, хранилище, задачи
  meng help               Эта справка
";

fn print_error(err: &meng_core::MengError) {
    eprintln!("Ошибка {}: {}", err.code_str(), err.message());
}

fn cmd_version() -> i32 {
    println!("Meng Core {CORE_API_VERSION}");
    println!("Версия API ядра: {CORE_API_VERSION}");
    0
}

fn cmd_check(path_text: &str) -> i32 {
    let path = Path::new(path_text);
    let manifest = match Manifest::load(path) {
        Ok(m) => m,
        Err(e) => {
            print_error(&e);
            return 1;
        }
    };
    let engine = MengEngine::new();
    if let Err(e) = engine.check_manifest_compatibility(&manifest) {
        print_error(&e);
        return 1;
    }
    let caps: Vec<String> = manifest
        .capabilities()
        .iter()
        .map(|c| c.as_str().to_string())
        .collect();
    println!("Манифест корректен, модуль совместим с ядром:");
    println!("  id:           {}", manifest.id());
    println!("  name:         {}", manifest.name());
    println!("  version:      {}", manifest.version());
    println!("  core_api:     {}", manifest.core_api());
    println!(
        "  capabilities: {}",
        if caps.is_empty() {
            "(нет)".to_string()
        } else {
            caps.join(", ")
        }
    );
    if !manifest.description().is_empty() {
        println!("  description:  {}", manifest.description());
    }
    println!("Ядро: API {CORE_API_VERSION} — OK");
    0
}

const DEMO_ALPHA: &str = "\
id = demo-alpha
name = Demo Alpha
version = 0.1.0
core_api = >=0.1.0, <0.2.0
description = Демонстрационный модуль с полным набором прав
capabilities = storage.read, storage.write, tasks.submit
";

const DEMO_BETA: &str = "\
id = demo-beta
name = Demo Beta
version = 0.1.0
core_api = >=0.1.0, <0.2.0
description = Модуль только для чтения и задач: запись ему запрещена манифестом
capabilities = storage.read, tasks.submit
";

fn cmd_demo() -> i32 {
    let mut engine = MengEngine::new();
    println!("Meng Core {CORE_API_VERSION} — демонстрация этапа 1");
    println!();

    // 1. Регистрация и включение модулей (совместимость проверена ядром).
    for text in [DEMO_ALPHA, DEMO_BETA] {
        let manifest = match Manifest::parse(text) {
            Ok(m) => m,
            Err(e) => {
                print_error(&e);
                return 1;
            }
        };
        let id = manifest.id().to_string();
        if let Err(e) = engine.register_module(manifest).and_then(|()| engine.enable_module(&id)) {
            print_error(&e);
            return 1;
        }
        println!("Модуль '{id}' зарегистрирован и включён");
    }
    println!();

    // 2. Хранилище: каждый модуль видит только свои данные.
    if let Err(e) = engine.storage_put("demo-alpha", "приветствие", "Добро пожаловать в Meng".as_bytes()) {
        print_error(&e);
        return 1;
    }
    match engine.storage_get("demo-alpha", "приветствие") {
        Ok(Some(bytes)) => println!(
            "demo-alpha прочитал своё значение: {:?}",
            String::from_utf8_lossy(&bytes)
        ),
        other => {
            eprintln!("Неожиданный результат чтения: {other:?}");
            return 1;
        }
    }
    match engine.storage_get("demo-beta", "приветствие") {
        Ok(None) => println!("demo-beta не видит чужие данные (ключ отсутствует) — изоляция работает"),
        other => {
            eprintln!("Нарушена изоляция хранилища: {other:?}");
            return 1;
        }
    }
    println!();

    // 3. Попытка записи без возможности — честный отказ с кодом.
    match engine.storage_put("demo-beta", "попытка", "нельзя".as_bytes()) {
        Err(e) => println!(
            "demo-beta попытался записать без права storage.write: отказ {} ({})",
            e.code_str(),
            e.message()
        ),
        Ok(()) => {
            eprintln!("Ошибка демо: запись без возможности должна быть запрещена");
            return 1;
        }
    }
    println!();

    // 4. Задача: выполняется только по tick от хоста.
    let counter = Rc::new(RefCell::new(0));
    let counter_in_task = Rc::clone(&counter);
    let task_id = match engine.submit_task("demo-alpha", "подсчёт", move || {
        *counter_in_task.borrow_mut() += 1;
        Ok(())
    }) {
        Ok(id) => id,
        Err(e) => {
            print_error(&e);
            return 1;
        }
    };
    println!("Задача {task_id} поставлена; до tick счётчик = {}", counter.borrow());
    let report = engine.tick_tasks(10);
    println!(
        "Вызван tick: выполнено {}, счётчик = {}, состояние задачи: {}",
        report.executed,
        counter.borrow(),
        engine
            .task_state(task_id)
            .map(|s| s.as_str().to_string())
            .unwrap_or_else(|| "нет данных".to_string())
    );
    println!();

    // 5. Отключение одного модуля не ломает остальные.
    if let Err(e) = engine.disable_module("demo-beta") {
        print_error(&e);
        return 1;
    }
    let info = engine.info();
    println!("demo-beta отключён. Состояние движка:");
    println!("  модулей: {} (включено: {})", info.modules_total, info.modules_enabled);
    println!("  задач: {} (ждёт выполнения: {})", info.tasks_total, info.tasks_pending);
    println!("  хранилище: {} байт", info.storage_bytes);
    println!();
    println!("Готово. Движок работает только когда хост вызывает tick — фона нет.");
    0
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(std::string::String::as_str) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print!("{HELP}");
            0
        }
        Some("version") | Some("--version") | Some("-V") => cmd_version(),
        Some("check") => match args.get(2) {
            Some(path) => cmd_check(path),
            None => {
                eprintln!("Ошибка использования: укажите файл манифеста");
                eprintln!("Пример: meng check ..\\examples\\demo-module\\meng.module");
                2
            }
        },
        Some("demo") => cmd_demo(),
        Some(other) => {
            eprintln!("Неизвестная команда: '{other}'");
            eprint!("{HELP}");
            2
        }
    }
}

fn main() {
    std::process::exit(run());
}
