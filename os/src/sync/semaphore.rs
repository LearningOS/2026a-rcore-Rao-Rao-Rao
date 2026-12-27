//! Semaphore

use crate::sync::UPSafeCell;
use crate::task::{block_current_and_run_next, current_task, wakeup_task, TaskControlBlock};
use alloc::{collections::VecDeque, sync::Arc, vec::Vec};

/// semaphore structure
pub struct Semaphore {
    /// semaphore inner
    pub inner: UPSafeCell<SemaphoreInner>,
}

pub struct SemaphoreInner {
    pub count: isize,
    pub holder: VecDeque<usize>,
    pub wait_queue: VecDeque<Arc<TaskControlBlock>>,
}

impl Semaphore {
    /// Create a new semaphore
    pub fn new(res_count: usize) -> Self {
        Self {
            inner: unsafe {
                UPSafeCell::new(SemaphoreInner {
                    count: res_count as isize,
                    holder: VecDeque::new(),
                    wait_queue: VecDeque::new(),
                })
            },
        }
    }

    /// up operation of semaphore
    pub fn up(&self) {
        let mut inner = self.inner.exclusive_access();
        inner.count += 1;
        // release one permit held by the caller
        inner.holder.pop_front();
        if inner.count <= 0 {
            if let Some(task) = inner.wait_queue.pop_front() {
                let tid = task
                    .inner_exclusive_access()
                    .res
                    .as_ref()
                    .map(|res| res.tid);
                if let Some(tid) = tid {
                    inner.holder.push_back(tid);
                }
                wakeup_task(task);
            }
        }
    }

    /// down operation of semaphore
    pub fn down(&self) -> isize {
        let mut inner = self.inner.exclusive_access();
        inner.count -= 1;
        if inner.count < 0 {
            inner.wait_queue.push_back(current_task().unwrap());
            drop(inner);
            block_current_and_run_next();
        } else {
            let tid = current_task()
                .unwrap()
                .inner_exclusive_access()
                .res
                .as_ref()
                .unwrap()
                .tid;
            inner.holder.push_back(tid);
        }
        0
    }

    /// Number of available permits
    pub fn available(&self) -> isize {
        self.inner.exclusive_access().count
    }

    /// Tids currently holding this semaphore
    pub fn holder_tids(&self) -> Vec<usize> {
        self.inner.exclusive_access().holder.iter().copied().collect()
    }

    /// Wait-for edges (waiter tid, holder tid)
    pub fn wait_edges(&self) -> Vec<(usize, usize)> {
        let inner = self.inner.exclusive_access();
        let mut edges = Vec::new();
        if inner.count < 0 {
            for task in inner.wait_queue.iter() {
                if let Some(res) = task.inner_exclusive_access().res.as_ref() {
                    for holder in inner.holder.iter() {
                        edges.push((res.tid, *holder));
                    }
                }
            }
        }
        edges
    }
}
