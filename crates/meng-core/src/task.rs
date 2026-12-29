//! TaskMang: кооперативный планировщик задач Meng.
//!
//! Модель этапа 1 — без фоновых потоков: задачи не выполняются сами,
//! пока хост (игра, приложение, цикл кадра) не вызовет
//! [`TaskManager::tick`]. Это прямое следствие архитектуры: «Meng не должен
//! постоянно работать в фоне». Хост решает, когда давать движку время.
//!
//! Изоляция ошибок: задача, вернувшая ошибку или запаниковавшая,
//! помечается [`TaskState::Failed`] и не останавливает остальные задачи.

use crate::{ErrorCode, MengError, Result};
use std::collections::BTreeMap;
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Идентификатор задачи (монотонно растёт в пределах экземпляра менеджера).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskId(pub u64);

impl TaskId {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "task-{}", self.0)
    }
}

/// Состояние задачи.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskState {
    /// Ждёт своего хода в `tick`.
    Pending,
    /// Успешно выполнена.
    Completed,
    /// Завершилась ошибкой или паникой (подробности — `TaskManager::error`).
    Failed,
    /// Отменена до выполнения.
    Cancelled,
}

impl TaskState {
    pub const fn as_str(self) -> &'static str {
        match self {
            TaskState::Pending => "pending",
            TaskState::Completed => "completed",
            TaskState::Failed => "failed",
            TaskState::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for TaskState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Отчёт одного вызова `tick`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickReport {
    /// Сколько задач было запущено в этом ходе.
    pub executed: usize,
    /// Сколько завершилось успешно.
    pub completed: usize,
    /// Сколько завершилось ошибкой.
    pub failed: usize,
}

type TaskFn = Box<dyn FnMut() -> Result<()>>;

struct TaskRecord {
    #[allow(dead_code)]
    name: String,
    state: TaskState,
    error: Option<MengError>,
    func: Option<TaskFn>,
}

/// Кооперативный менеджер задач. Не создаёт потоков.
#[derive(Default)]
pub struct TaskManager {
    tasks: BTreeMap<TaskId, TaskRecord>,
    next_id: u64,
}

impl std::fmt::Debug for TaskManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskManager")
            .field("pending", &self.pending_count())
            .field("total", &self.tasks.len())
            .finish_non_exhaustive()
    }
}

impl TaskManager {
    pub fn new() -> Self {
        TaskManager {
            tasks: BTreeMap::new(),
            next_id: 1,
        }
    }

    /// Поставить задачу в очередь. Сама задача при этом не выполняется.
    pub fn submit(
        &mut self,
        name: impl Into<String>,
        task: impl FnMut() -> Result<()> + 'static,
    ) -> Result<TaskId> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(MengError::invalid_argument(
                "имя задачи не должно быть пустым",
            ));
        }
        let id = TaskId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or_else(|| {
            MengError::new(
                ErrorCode::InvalidState,
                "исчерпан запас идентификаторов задач",
            )
        })?;
        self.tasks.insert(
            id,
            TaskRecord {
                name,
                state: TaskState::Pending,
                error: None,
                func: Some(Box::new(task)),
            },
        );
        Ok(id)
    }

    /// Отменить ожидание задачи. Выполненные/отменённые задачи отменить нельзя.
    pub fn cancel(&mut self, id: TaskId) -> Result<()> {
        let record = self.tasks.get_mut(&id).ok_or_else(|| {
            MengError::not_found(format!("задача {id} не найдена"))
        })?;
        match record.state {
            TaskState::Pending => {
                record.state = TaskState::Cancelled;
                record.func = None;
                Ok(())
            }
            other => Err(MengError::invalid_state(format!(
                "задачу {id} нельзя отменить: она уже в состоянии {other}"
            ))),
        }
    }

    pub fn state(&self, id: TaskId) -> Option<TaskState> {
        self.tasks.get(&id).map(|r| r.state)
    }

    /// Ошибка задачи, завершившейся с [`TaskState::Failed`].
    pub fn error(&self, id: TaskId) -> Option<&MengError> {
        self.tasks.get(&id).and_then(|r| r.error.as_ref())
    }

    pub fn pending_count(&self) -> usize {
        self.tasks
            .values()
            .filter(|r| r.state == TaskState::Pending)
            .count()
    }

    pub fn total_count(&self) -> usize {
        self.tasks.len()
    }

    /// Выполнить не более `max_tasks` самых старых ожидающих задач.
    ///
    /// Паника в одной задаче превращается в её ошибку
    /// ([`ErrorCode::TaskFailed`]) и не останавливает остальные.
    /// На платформах со стратегией паники `abort` (например, некоторые
    /// Wasm-профили) перехватить панику нельзя — это ограничение платформы,
    /// а не ядра; см. docs/SECURITY.md.
    pub fn tick(&mut self, max_tasks: usize) -> TickReport {
        let mut report = TickReport::default();
        if max_tasks == 0 {
            return report;
        }
        let ready: Vec<TaskId> = self
            .tasks
            .iter()
            .filter(|(_, r)| r.state == TaskState::Pending)
            .take(max_tasks)
            .map(|(id, _)| *id)
            .collect();

        for id in ready {
            let Some(record) = self.tasks.get_mut(&id) else {
                continue;
            };
            let Some(mut func) = record.func.take() else {
                continue;
            };
            report.executed += 1;
            let outcome = catch_unwind(AssertUnwindSafe(|| func()));
            // Задача после выполнения не хранится: повторный запуск невозможен.
            drop(func);
            match outcome {
                Ok(Ok(())) => {
                    record.state = TaskState::Completed;
                    report.completed += 1;
                }
                Ok(Err(e)) => {
                    record.state = TaskState::Failed;
                    record.error = Some(e);
                    report.failed += 1;
                }
                Err(payload) => {
                    // Передаём внутренний dyn Any, а не сам Box: downcast
                    // по Box всегда вернёт «причина не указана».
                    let detail = panic_detail(payload.as_ref());
                    record.state = TaskState::Failed;
                    record.error = Some(MengError::task_failed(format!(
                        "задача {id} завершилась паникой: {detail}"
                    )));
                    report.failed += 1;
                }
            }
        }
        report
    }
}

fn panic_detail(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "причина не указана".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn submitted_task_runs_only_on_tick_and_in_order() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let mut tm = TaskManager::new();
        let mut ids = Vec::new();
        for n in 1..=3 {
            let order = Rc::clone(&order);
            ids.push(
                tm.submit(format!("step-{n}"), move || {
                    order.borrow_mut().push(n);
                    Ok(())
                })
                .unwrap(),
            );
        }
        assert_eq!(tm.pending_count(), 3);
        assert!(order.borrow().is_empty(), "без tick ничего не выполняется");

        let report = tm.tick(2);
        assert_eq!(report.executed, 2);
        assert_eq!(report.completed, 2);
        assert_eq!(*order.borrow(), vec![1, 2]);

        let report = tm.tick(10);
        assert_eq!(report.completed, 1);
        assert_eq!(*order.borrow(), vec![1, 2, 3]);
        assert_eq!(tm.state(ids[0]), Some(TaskState::Completed));
        assert_eq!(tm.pending_count(), 0);
    }

    #[test]
    fn failing_task_records_error_and_does_not_stop_others() {
        let mut tm = TaskManager::new();
        let bad = tm
            .submit("bad", || {
                Err(MengError::invalid_argument("намеренная ошибка"))
            })
            .unwrap();
        let good = tm.submit("good", || Ok(())).unwrap();
        let report = tm.tick(10);
        assert_eq!(report.failed, 1);
        assert_eq!(report.completed, 1);
        assert_eq!(tm.state(bad), Some(TaskState::Failed));
        assert_eq!(tm.state(good), Some(TaskState::Completed));
        let err = tm.error(bad).unwrap();
        assert_eq!(err.code(), ErrorCode::InvalidArgument);
        assert!(err.message().contains("намеренная ошибка"));
    }

    #[cfg(panic = "unwind")]
    #[test]
    fn panicking_task_is_isolated() {
        let mut tm = TaskManager::new();
        let bad = tm
            .submit("bad", || panic!("взрыв внутри задачи"))
            .unwrap();
        let good = tm.submit("good", || Ok(())).unwrap();
        let report = tm.tick(10);
        assert_eq!(report.failed, 1);
        assert_eq!(report.completed, 1);
        assert_eq!(tm.state(good), Some(TaskState::Completed));
        let err = tm.error(bad).unwrap();
        assert_eq!(err.code(), ErrorCode::TaskFailed);
        assert!(err.message().contains("взрыв внутри задачи"));
    }

    #[test]
    fn cancel_works_only_for_pending_tasks() {
        let mut tm = TaskManager::new();
        let id = tm.submit("job", || Ok(())).unwrap();
        tm.cancel(id).unwrap();
        assert_eq!(tm.state(id), Some(TaskState::Cancelled));
        // Отменённая задача не запускается.
        assert_eq!(tm.tick(10).executed, 0);
        // Повторная отмена — ошибка состояния.
        assert_eq!(tm.cancel(id).unwrap_err().code(), ErrorCode::InvalidState);
        // Несуществующая задача — NotFound.
        assert_eq!(
            tm.cancel(TaskId(999)).unwrap_err().code(),
            ErrorCode::NotFound
        );
    }

    #[test]
    fn empty_task_name_is_rejected() {
        let mut tm = TaskManager::new();
        assert_eq!(
            tm.submit("  ", || Ok(())).unwrap_err().code(),
            ErrorCode::InvalidArgument
        );
    }
}
