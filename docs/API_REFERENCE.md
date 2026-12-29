# Справочник API Meng Core — этап 1

Все публичные типы экспортируются из крата `meng_core`. Результат операций
обычно имеет тип `meng_core::Result<T> = Result<T, MengError>`.

## Версии

### `Version`

Версия `major.minor.patch`.

```rust
use meng_core::Version;

let api = Version::new(0, 1, 0);
let parsed = Version::parse("0.1.0")?;
assert_eq!(api, parsed);
assert_eq!(api.to_string(), "0.1.0");
# Ok::<(), meng_core::MengError>(())
```

Методы: `new`, `parse`, `major`, `minor`, `patch`. Тип реализует Ordering:
сравнение идёт по major → minor → patch.

### `VersionReq`

Требование к версии, например `>=0.1.0, <0.2.0`.

- Допустимые операторы: `==`, `=`, `>`, `>=`, `<`, `<=`.
- Несколько условий разделяются запятой; все должны выполняться.
- Методы: `VersionReq::parse`, `matches`, `Display`.

### `CORE_API_VERSION`

```rust
pub const CORE_API_VERSION: Version = Version::new(0, 1, 0);
```

## Ошибки

### `MengError`

Поля не изменяются напрямую; используйте методы:

| Метод | Смысл |
|---|---|
| `code()` | Тип `ErrorCode` |
| `code_str()` | Стабильная строка, например `MENG-1006` |
| `message()` | Понятное сообщение без кода |
| `Display` | `MENG-xxxx: сообщение` |

`ErrorCode::number()` возвращает числовую часть, например `1006`.
Коды не переиспользуются для другого смысла.

| Код | Когда встречается |
|---|---|
| `MENG-1001` | Недопустимый аргумент |
| `MENG-1002` | Повторная регистрация идентификатора |
| `MENG-1003` | Не найден модуль или задача |
| `MENG-1004` | Недопустимый переход состояния |
| `MENG-1005` | Некорректная версия или требование |
| `MENG-1006` | Несовместимая версия API ядра |
| `MENG-1007` | Некорректный манифест |
| `MENG-1008` | Не хватает возможности модуля |
| `MENG-1009` | Операция у отключённого/невключённого модуля |
| `MENG-1010` | Задача завершилась ошибкой или паникой |
| `MENG-1011` | Превышена квота хранилища |
| `MENG-1012` | Ошибка файлового ввода-вывода |

## Манифесты и возможности

### `Manifest`

```rust
use meng_core::Manifest;

let manifest = Manifest::parse(
    "id = demo\n\
     name = Demo\n\
     version = 0.1.0\n\
     core_api = >=0.1.0, <0.2.0\n\
     capabilities = storage.read, storage.write\n",
)?;
assert_eq!(manifest.id(), "demo");
# Ok::<(), meng_core::MengError>(())
```

- `Manifest::parse(&str)` — разобрать текст.
- `Manifest::load(&Path)` — прочитать файл.
- Геттеры: `id`, `name`, `version`, `core_api`, `description`, `capabilities`.
- `validate_module_id(&str)` — независимая проверка идентификатора.

Обязательные ключи: `id`, `name`, `version`, `core_api`.
Необязательные: `description`, `capabilities`.
Неизвестные и повторные ключи отклоняются.

### `Capability`, `CapabilitySet`

Текущие возможности:

| Имя в манифесте | Операция |
|---|---|
| `storage.read` | Чтение ключей и значений, объёма хранилища |
| `storage.write` | Запись и удаление значений |
| `tasks.submit` | Постановка задач |

`CapabilitySet::require(Capability::...)` возвращает `MENG-1008`, если
возможность не выдана. Набор возможностей неизменяем после разбора
манифеста.

## Реестр модулей

### `ModuleRegistry`

Создаётся через `ModuleRegistry::new(Version)`.

| Метод | Смысл |
|---|---|
| `register(Manifest)` | Проверить совместимость и зарегистрировать |
| `enable(id)` / `disable(id)` | Изменить состояние |
| `unregister(id)` | Снять модуль; включённый удалить нельзя |
| `info(id)` | Получить `Option<ModuleInfo>` |
| `manifest(id)` | Получить манифест |
| `list()` | Список модулей в порядке id |
| `require_enabled(id)` | Манифест только для включённого модуля |
| `check_compatibility(manifest)` | Проверка без изменения реестра |

Состояния: `ModuleState::Registered`, `Enabled`, `Disabled`.
`ModuleInfo` содержит id, имя, версию, состояние и возможности.

## TaskMang

### `TaskManager`

- `submit(name, task) -> Result<TaskId>` ставит задачу; сама задача при этом
  не выполняется.
- `tick(max_tasks) -> TickReport` выполняет до `max_tasks` самых старых
  ожидающих задач.
- `cancel(TaskId)` отменяет только ожидающую задачу.
- `state(TaskId)` и `error(TaskId)` возвращают состояние и ошибку.

Задача — `FnMut() -> Result<()> + 'static`. Типы не требуют `Send`, поскольку
в текущей реализации нет фоновых потоков. `TickReport` содержит поля
`executed`, `completed`, `failed`.

Состояния задачи: `Pending`, `Completed`, `Failed`, `Cancelled`.
Паника перехватывается там, где платформа поддерживает unwind; она
превращается в `TaskFailed` (`MENG-1010`) и не останавливает другие задачи.

## Фасад движка

### `MengEngine`

```rust
use meng_core::{Manifest, MengEngine};

let mut engine = MengEngine::new();
let manifest = Manifest::parse(
    "id = demo\nname = Demo\nversion = 0.1.0\ncore_api = >=0.1.0\ncapabilities = storage.read, storage.write\n"
)?;
engine.register_module(manifest)?;
engine.enable_module("demo")?;
engine.storage_put("demo", "key", b"value")?;
assert_eq!(engine.storage_get("demo", "key")?, Some(b"value".to_vec()));
# Ok::<(), meng_core::MengError>(())
```

| Группа | Методы |
|---|---|
| Модули | `register_module`, `load_module`, `enable_module`, `disable_module`, `unregister_module`, `module_info`, `modules`, `is_module_enabled` |
| Проверка | `check_manifest_compatibility` |
| Хранилище | `storage_put`, `storage_get`, `storage_delete`, `storage_keys`, `storage_usage` |
| Задачи | `submit_task`, `tick_tasks`, `cancel_task`, `task_state`, `task_error` |
| Диагностика | `core_api_version`, `info` |

`EngineInfo` содержит версии, счётчики модулей и задач, объём хранилища
и квоту на модуль. `MengEngine::with_api_version` позволяет тестам и
инструментам явно выбрать проверяемую версию API.

**Граница безопасности текущего API:** `module_id` — это идентичность,
которую хост передаёт ядру. Внешние Wasm-модули ещё не исполняются. При
добавлении Wasm-runtime идентификатор должен создаваться хостом при
загрузке и передаваться только через авторизованный контекст вызова, а не
приниматься от неизвестного кода произвольно.

## Хранилище этапа 1

- Данные находятся в памяти экземпляра `MengEngine`.
- Пространство ключей изолировано по `module_id`.
- Ключ: 1–256 байт; значение: произвольные байты.
- Квота по умолчанию: 1 МиБ на модуль, включая ключи и значения.
- При снятии модуля его пространство хранилища удаляется.
- Диск, шифрование и долговременное сохранение пока не реализованы.
