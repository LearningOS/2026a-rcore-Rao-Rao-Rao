# lab3：进程管理与调度

## 实验目标

在地址空间与分时多任务的基础上，实现进程树（`fork` / `exec` / `waitpid` / `spawn`）、`initproc` 回收孤儿进程，以及基于优先级的 stride 调度，同时补齐 `sys_get_time`、`sys_mmap`、`sys_munmap`。

## 实现内容

### 1. 进程生命周期

`TaskControlBlockInner` 保存 `parent: Option<Weak<TaskControlBlock>>` 与 `children: Vec<Arc<TaskControlBlock>>`，形成进程树。

- `fork` 复制父进程地址空间（含 TrapContext、用户栈和堆），子进程 `a0 = 0`，加入父亲 `children`。
- `exec` 用新 ELF 替换 `memory_set` 与 `trap_cx_ppn`，重建 `TrapContext`，保留 pid、内核栈和父子关系。
- `spawn` 不复制父进程内存，直接由目标 ELF 建立新地址空间并挂到父进程 `children`，避免 fork 后再 exec 的重复拷贝。
- `exit_current_and_run_next` 把退出进程置为 `Zombie`、记录 `exit_code`，将其子进程过继给 `INITPROC`，回收用户空间后调度下一个任务。
- `sys_waitpid` 在 `children` 中查找指定 pid（或 `-1` 表示任意子进程）；找到僵尸进程后移除并返回退出码，仍在运行则返回 -2，不存在返回 -1。

### 2. stride 调度

`TaskControlBlockInner` 增加 `priority`（默认 2）和 `stride`。`sys_set_priority` 仅接受 `prio >= 2`，写入当前任务的 `priority` 并返回该值，非法值返回 -1。

`TaskManager::fetch` 从就绪队列中选 `stride` 最小的任务，并令 `stride += max(BIG_STRIDE / priority, 1)`，其中 `BIG_STRIDE = 1 << 20`。`add` 把新入队任务的 `stride` 对齐到队列当前最小值，避免新进程长时间独占或饥饿。

### 3. 内存与时间系统调用

- `sys_get_time`：用 `translated_byte_buffer` 按页拆分用户缓冲区写入 `TimeVal`，支持跨页访问。
- `sys_mmap`：检查 `start` 页对齐、`len > 0`、`prot` 合法且不越过 `TRAMPOLINE`，按 `prot` 构造带 `U` 位的 `MapPermission`，通过 `insert_mmap_area` 拒绝与已有区域重叠后插入 `Framed` 映射。
- `sys_munmap`：检查页对齐与范围，通过 `remove_mmap_area` 解除映射并把部分解除的 `MapArea` 拆成左右两段，转移剩余页帧所有权。

## 测试与结果

本地 `make -C ci-user test CHAPTER=5` 通过，包含 ch4 原有用例以及：

- `ch5_spawn0` / `ch5_spawn1`：连续创建 40 个子进程并等待回收，`wait` 与 `waitpid` 返回正确的 pid 与退出码。
- `ch5_setprio`：合法优先级返回设定值，非法值（0、1、负数）返回 -1。
