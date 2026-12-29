//! Ошибки Meng Core.
//!
//! Каждая ошибка имеет стабильный код (`MENG-1xxx`) и понятное сообщение
//! на русском языке. Коды — часть публичного API: их нельзя менять и удалять,
//! новые ошибки добавляются только новыми кодами в конце списка.
//! Сообщения можно улучшать/переводить, не ломая вызывающий код:
//! логику ветвления строят по коду, а не по тексту.

use std::fmt;

/// Стабильный код ошибки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ErrorCode {
    /// Передан недопустимый аргумент (пустой идентификатор, имя задачи и т. п.).
    InvalidArgument = 1001,
    /// Сущность с таким идентификатором уже существует.
    DuplicateId = 1002,
    /// Запрошенная сущность не найдена.
    NotFound = 1003,
    /// Операция недопустима в текущем состоянии (например, модуль уже включён).
    InvalidState = 1004,
    /// Строка версии не соответствует формату `X.Y.Z` или требования `>=X.Y.Z`.
    VersionParse = 1005,
    /// Версия модуля несовместима с версией ядра.
    IncompatibleVersion = 1006,
    /// Манифест модуля некорректен.
    InvalidManifest = 1007,
    /// Модулю не предоставлена обязательная возможность (capability).
    CapabilityDenied = 1008,
    /// Операция требует включённый модуль, а модуль отключён или ещё не включён.
    ModuleDisabled = 1009,
    /// Задача завершилась ошибкой или паникой.
    TaskFailed = 1010,
    /// Исчерпана квота хранилища модуля.
    StorageQuotaExceeded = 1011,
    /// Ошибка ввода-вывода (например, не удалось прочитать файл манифеста).
    Io = 1012,
}

impl ErrorCode {
    /// Числовой код, например `1001`.
    pub const fn number(self) -> u32 {
        self as u32
    }

    /// Текстовый стабильный код, например `"MENG-1001"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorCode::InvalidArgument => "MENG-1001",
            ErrorCode::DuplicateId => "MENG-1002",
            ErrorCode::NotFound => "MENG-1003",
            ErrorCode::InvalidState => "MENG-1004",
            ErrorCode::VersionParse => "MENG-1005",
            ErrorCode::IncompatibleVersion => "MENG-1006",
            ErrorCode::InvalidManifest => "MENG-1007",
            ErrorCode::CapabilityDenied => "MENG-1008",
            ErrorCode::ModuleDisabled => "MENG-1009",
            ErrorCode::TaskFailed => "MENG-1010",
            ErrorCode::StorageQuotaExceeded => "MENG-1011",
            ErrorCode::Io => "MENG-1012",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Единый тип ошибки Meng Core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MengError {
    code: ErrorCode,
    message: String,
}

impl MengError {
    /// Создать ошибку с произвольным сообщением.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        MengError {
            code,
            message: message.into(),
        }
    }

    /// Код ошибки.
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Текстовый код, например `"MENG-1006"`.
    pub const fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    /// Понятное сообщение для пользователя.
    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn duplicate_id(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::DuplicateId, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidState, message)
    }

    pub fn version_parse(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::VersionParse, message)
    }

    pub fn incompatible_version(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::IncompatibleVersion, message)
    }

    pub fn invalid_manifest(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidManifest, message)
    }

    pub fn capability_denied(capability: &str) -> Self {
        Self::new(
            ErrorCode::CapabilityDenied,
            format!("модулю не предоставлена возможность '{capability}'"),
        )
    }

    pub fn module_disabled(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ModuleDisabled, message)
    }

    pub fn task_failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::TaskFailed, message)
    }

    pub fn storage_quota_exceeded(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::StorageQuotaExceeded, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Io, message)
    }
}

impl fmt::Display for MengError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code_str(), self.message)
    }
}

impl std::error::Error for MengError {}

/// Удобный алиас результата для API ядра.
pub type Result<T> = std::result::Result<T, MengError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_contains_stable_code_and_message() {
        let err = MengError::incompatible_version("требуется ядро >=0.2.0");
        assert_eq!(err.code(), ErrorCode::IncompatibleVersion);
        assert_eq!(err.code_str(), "MENG-1006");
        assert_eq!(err.message(), "требуется ядро >=0.2.0");
        assert_eq!(format!("{err}"), "MENG-1006: требуется ядро >=0.2.0");
    }

    #[test]
    fn all_error_codes_match_their_numbers() {
        let codes = [
            ErrorCode::InvalidArgument,
            ErrorCode::DuplicateId,
            ErrorCode::NotFound,
            ErrorCode::InvalidState,
            ErrorCode::VersionParse,
            ErrorCode::IncompatibleVersion,
            ErrorCode::InvalidManifest,
            ErrorCode::CapabilityDenied,
            ErrorCode::ModuleDisabled,
            ErrorCode::TaskFailed,
            ErrorCode::StorageQuotaExceeded,
            ErrorCode::Io,
        ];
        for (index, code) in codes.iter().enumerate() {
            assert_eq!(code.number(), 1001 + index as u32, "код {code:?}");
            assert_eq!(code.as_str(), format!("MENG-{}", code.number()).leak());
        }
    }
}
