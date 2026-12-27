//!Implementation of [`TaskManager`]
use super::TaskControlBlock;
use crate::sync::UPSafeCell;
use alloc::collections::VecDeque;
use alloc::sync::Arc;
use lazy_static::*;
const BIG_STRIDE: usize = 1 << 20;

/// Stride scheduler ready queue.
pub struct TaskManager {
    ready_queue: VecDeque<Arc<TaskControlBlock>>,
}

impl TaskManager {
    /// Create an empty ready queue.
    pub fn new() -> Self {
        Self {
            ready_queue: VecDeque::new(),
        }
    }
    /// Add a task back to the ready queue.
    pub fn add(&mut self, task: Arc<TaskControlBlock>) {
        if let Some(min_stride) = self
            .ready_queue
            .iter()
            .map(|t| t.inner_exclusive_access().stride)
            .min()
        {
            task.inner_exclusive_access().stride = min_stride;
        }
        self.ready_queue.push_back(task);
    }
    /// Pick the task with the smallest stride and advance its stride.
    pub fn fetch(&mut self) -> Option<Arc<TaskControlBlock>> {
        let idx = self
            .ready_queue
            .iter()
            .enumerate()
            .min_by_key(|(_, t)| t.inner_exclusive_access().stride)?
            .0;
        let task = self.ready_queue.remove(idx).unwrap();
        let mut inner = task.inner_exclusive_access();
        let step = (BIG_STRIDE / inner.priority.max(1)).max(1);
        inner.stride = inner.stride.saturating_add(step);
        drop(inner);
        Some(task)
    }
}

lazy_static! {
    /// TASK_MANAGER instance through lazy_static!
    pub static ref TASK_MANAGER: UPSafeCell<TaskManager> =
        unsafe { UPSafeCell::new(TaskManager::new()) };
}

/// Add process to ready queue
pub fn add_task(task: Arc<TaskControlBlock>) {
    //trace!("kernel: TaskManager::add_task");
    TASK_MANAGER.exclusive_access().add(task);
}

/// Take a process out of the ready queue
pub fn fetch_task() -> Option<Arc<TaskControlBlock>> {
    //trace!("kernel: TaskManager::fetch_task");
    TASK_MANAGER.exclusive_access().fetch()
}
