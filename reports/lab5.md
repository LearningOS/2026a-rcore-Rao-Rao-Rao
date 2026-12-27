# lab5：并发与死锁检测

## 实验目标

在进程/线程分离的内核上支持用户级线程、互斥锁、信号量、条件变量与管道，并实现资源分配图的死锁检测，使陷入死锁的线程收到 `-0xdead` 而非永久阻塞。

## 实现内容

### 1. 同步原语

`MutexSpin` 在不可获得锁时让出 CPU；`MutexBlocking` 维护等待队列与 `holding_tid`，解锁时把锁直接转交给队首等待线程并更新 `holding_tid`，避免唤醒后再次竞争。

`Semaphore` 维护 `count`、`holder`（当前持有者 tid 队列）与 `wait_queue`。`down` 成功时记录持有者，失败时阻塞；`up` 有等待者时把资源交给队首并登记为新的持有者，无等待者时释放一个持有者。

`Condvar` 的 `wait` 先释放互斥锁、入队阻塞，被 `signal` 唤醒后重新获取互斥锁。

### 2. 死锁检测

`ProcessControlBlockInner` 增加 `deadlock_detect` 开关，由 `sys_enable_deadlock_detect` 设置。

`Mutex` trait 增加 `holder_tids` 和 `wait_edges`，`Semaphore` 提供同名方法，用于导出每个阻塞等待者到对应资源持有者的等待边。在 `mutex_lock` 与 `semaphore_down` 即将阻塞前，收集进程内所有等待边，并加入当前线程指向目标资源持有者的边，从当前 tid 出发做有向图遍历；若能回到当前 tid 则判定存在环，直接返回 `-0xdead`，不把线程加入等待队列。

- `ch8_deadlock_mutex1`：单线程重复锁同一把 blocking mutex，形成自环，返回 `-0xdead` 后仍能正常解锁。
- `ch8_deadlock_sem1`：三个线程分别持有 sem2、sem2+sem1、sem3，再分别请求 sem1、sem3、sem2，构成环形等待，至少一个线程收到 `-0xdead` 并退出。
- `ch8_deadlock_sem2`：资源充足且无环，所有线程正常结束。

### 3. 其余系统调用

补齐 `fstat`、`linkat`、`unlinkat`、`get_time`、`mmap`、`munmap`、`spawn`、`set_priority`；easy-fs 侧支持 `nlink` 与硬链接回收，并在宿主打包器路径上每次写后刷盘。

## 测试与结果

本地 `make -C ci-user test CHAPTER=8` 通过，覆盖 ch2b/ch3b/ch5b/ch6b/ch7b 基础测试与 ch8 全部并发测试：

- `ch7b_pipetest`：管道读写与 `dup`、父子进程共享。
- `ch8b_threads` / `ch8b_threads_arg`：线程创建、参数传递与 `waittid`。
- `ch8b_mpsc_sem` / `ch8b_sync_sem`：信号量同步与生产者消费者。
- `ch8b_phil_din_mutex` / `ch8b_race_adder_mutex_spin`：互斥锁与自旋锁互斥。
- `ch8b_test_condvar`：条件变量等待与唤醒。
- `ch8_deadlock_mutex1` / `sem1` / `sem2`：死锁检出与无误报。
