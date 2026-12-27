# lab1：多道程序与分时多任务

## 实验目标

在 ch2 批处理系统的基础上，让多个应用同时驻留内存，通过任务上下文切换与时钟中断实现分时多任务，并补齐 `sys_trace` 系统调用。

## 实现内容

### 1. 任务控制块与任务管理器

`TaskControlBlock` 记录任务状态、任务上下文 `TaskContext`，以及每种系统调用的累计调用次数 `syscall_count`。`TaskManager` 为每个应用预先建立 `TaskContext::goto_restore(init_app_cx(i))`，初始状态均为 `Ready`。

调度策略为轮转：`find_next_task` 从当前任务之后开始找第一个 `Ready` 任务；没有可运行任务时内核结束。切换通过 `__switch` 保存当前任务上下文并恢复下一任务上下文，其中 `ra` 指向 `__restore`，从而从 S 态返回 U 态。

### 2. 分时调度

`rust_main` 中开启 S 态时钟中断并设置下一次触发时间。`trap_handler` 处理 `SupervisorTimer`：重新设置比较寄存器后调用 `suspend_current_and_run_next`，把当前任务置为 `Ready` 并切换到下一个任务。应用主动调用 `sys_yield` 或 `sys_exit` 时走相同调度路径，区别只是退出任务标记为 `Exited`。

### 3. sys_trace

用户库通过 `TraceRequest` 区分三种请求（0/1/2）：

- `Read`：读取当前应用地址空间内的一个字节，返回字节值；地址非法返回 -1。
- `Write`：向当前应用地址空间写入一个字节，成功返回 0，非法返回 -1。
- `Syscall`：返回当前任务对指定系统调用的累计次数。

地址检查由 `loader::is_user_addr` 完成，只允许当前应用的代码装载区间和对应的用户栈区间，避免读写内核或其他应用的内存。系统调用计数在 `trap_handler` 的 `UserEnvCall` 分支中、进入 `syscall()` 之前递增，因此 `count_syscall(SYSCALL_TRACE)` 会把本次查询自身也计入。

## 测试与结果

本地使用 `make -C ci-user test CHAPTER=3` 验证，包含 `ch3_sleep`、`ch3_sleep1`、`ch3_trace` 以及 `ch3b_yield0/1/2`，并核对 `reports/lab1.md` 存在。

关键观察：

- `ch3_sleep` / `ch3_sleep1`：时钟中断正常唤醒并切换任务，睡眠时间与实际经过的 tick 相符。
- `ch3_trace`：对 `get_time`、`yield`、`write`、`trace` 的调用次数统计与断言一致；`trace_read` / `trace_write` 能读写应用栈上的变量，对内核地址与越界地址返回 -1。
- `ch3b_yield*`：多个应用交替输出，未出现批处理模式下前一个应用独占 CPU 的问题。

## 遇到的问题

实现 `sys_trace` 时先要确保计数包含当前这次 `sys_trace` 调用，因此计数递增放在 `trap_handler` 中而不是各个 syscall 函数内部。地址范围需要同时覆盖应用代码段和用户栈，否则 `ch3_trace` 中读写栈上局部变量 `var` 会失败；同时排除 `0x80200000` 等内核地址，防止用户程序通过 trace 读写内核数据。
