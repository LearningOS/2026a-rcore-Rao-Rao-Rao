//! Mutex (spin-like and blocking(sleep))

use super::UPSafeCell;
use crate::task::TaskControlBlock;
use crate::task::{block_current_and_run_next, suspend_current_and_run_next};
use crate::task::{current_task, wakeup_task};
use alloc::{collections::VecDeque, sync::Arc, vec::Vec};

/// Mutex trait
pub trait Mutex: Sync + Send {
    /// Lock the mutex, return -0xdead on deadlock
    fn lock(&self) -> isize;
    /// Unlock the mutex
    fn unlock(&self);
    /// Tid holding this mutex
    fn holder_tids(&self) -> Vec<usize> {
        Vec::new()
    }
    /// Wait-for edges (waiter tid, holder tid)
    fn wait_edges(&self) -> Vec<(usize, usize)> {
        Vec::new()
    }
}

/// Spinlock Mutex struct
pub struct MutexSpin {
    locked: UPSafeCell<bool>,
}

impl MutexSpin {
    /// Create a new spinlock mutex
    pub fn new() -> Self {
        Self {
            locked: unsafe { UPSafeCell::new(false) },
        }
    }
}

impl Mutex for MutexSpin {
    /// Lock the spinlock mutex
    fn lock(&self) -> isize {
        loop {
            let mut locked = self.locked.exclusive_access();
            if *locked {
                drop(locked);
                suspend_current_and_run_next();
                continue;
            } else {
                *locked = true;
                return 0;
            }
        }
    }

    fn unlock(&self) {
        let mut locked = self.locked.exclusive_access();
        *locked = false;
    }
}

/// Blocking Mutex struct
pub struct MutexBlocking {
    inner: UPSafeCell<MutexBlockingInner>,
}

pub struct MutexBlockingInner {
    locked: bool,
    holding_tid: Option<usize>,
    wait_queue: VecDeque<Arc<TaskControlBlock>>,
}

impl MutexBlocking {
    /// Create a new blocking mutex
    pub fn new() -> Self {
        Self {
            inner: unsafe {
                UPSafeCell::new(MutexBlockingInner {
                    locked: false,
                    holding_tid: None,
                    wait_queue: VecDeque::new(),
                })
            },
        }
    }
}

impl Mutex for MutexBlocking {
    /// lock the blocking mutex
    fn lock(&self) -> isize {
        let mut mutex_inner = self.inner.exclusive_access();
        if mutex_inner.locked {
            mutex_inner.wait_queue.push_back(current_task().unwrap());
            drop(mutex_inner);
            block_current_and_run_next();
        } else {
            mutex_inner.locked = true;
            mutex_inner.holding_tid = Some(
                current_task()
                    .unwrap()
                    .inner_exclusive_access()
                    .res
                    .as_ref()
                    .unwrap()
                    .tid,
            );
        }
        0
    }

    /// unlock the blocking mutex
    fn unlock(&self) {
        let mut mutex_inner = self.inner.exclusive_access();
        assert!(mutex_inner.locked);
        if let Some(waking_task) = mutex_inner.wait_queue.pop_front() {
            let tid = waking_task
                .inner_exclusive_access()
                .res
                .as_ref()
                .map(|res| res.tid);
            mutex_inner.holding_tid = tid;
            wakeup_task(waking_task);
        } else {
            mutex_inner.locked = false;
            mutex_inner.holding_tid = None;
        }
    }

    fn holder_tids(&self) -> Vec<usize> {
        let inner = self.inner.exclusive_access();
        inner.holding_tid.into_iter().collect()
    }

    fn wait_edges(&self) -> Vec<(usize, usize)> {
        let inner = self.inner.exclusive_access();
        let mut edges = Vec::new();
        if let Some(holder) = inner.holding_tid {
            for task in inner.wait_queue.iter() {
                if let Some(res) = task.inner_exclusive_access().res.as_ref() {
                    edges.push((res.tid, holder));
                }
            }
        }
        edges
    }
}
