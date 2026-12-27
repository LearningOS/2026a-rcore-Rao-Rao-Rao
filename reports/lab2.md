# lab2：地址空间

## 实验目标

基于 Sv39 三级页表为每个应用建立独立的虚拟地址空间，实现物理页帧分配、ELF 加载、跨页数据访问、`mmap` / `munmap` 以及基于页表的 `sys_trace`。

## 实现内容

### 1. 地址与页表

`address.rs` 定义 `PhysAddr`、`VirtAddr`、`PhysPageNum`、`VirtPageNum` 及相互转换；`VirtPageNum::indexes` 将 VPN 拆成三级页表索引，`VirtAddr::from` 对高地址做符号扩展。

`page_table.rs` 实现 Sv39 PTE（`V/R/W/X/U/G/A/D` 位）与三级页表。`find_pte_create` 在中间级页表项无效分配新页帧，`map` / `unmap` / `translate` 完成映射与查询，`token` 生成 `satp` 值。`translated_byte_buffer` 按页拆分用户缓冲区，支持跨页读写。

### 2. 物理页帧与内核地址空间

`frame_allocator.rs` 用栈式分配器管理 `ekernel` 到 `MEMORY_END` 之间的页帧；`FrameTracker` 在分配时清零页帧，析构时自动回收。

`MemorySet::new_kernel` 以恒等映射建立内核地址空间，映射 `.text`、`.rodata`、`.data`、`.bss`、物理内存与 trampoline，权限按段区分。`remap_test` 验证 `.text`/`.rodata` 不可写、`.data` 不可执行。

### 3. 应用地址空间

`MemorySet::from_elf` 解析 ELF 的 `PT_LOAD` 段，按段权限建立 `Framed` 映射并拷贝段数据，随后映射用户栈、堆区（sbrk 用）与 TrapContext，最后映射 trampoline。`TaskControlBlock::new` 同时为应用分配内核栈，并在 TrapContext 中保存内核 `satp`、内核栈指针与 `trap_handler` 入口。

`trap.S` 借助 trampoline 页完成用户/内核页表切换，`trap_return` 跳到 trampoline 中的 `__restore` 返回用户态。

### 4. 系统调用

- `sys_get_time`：用 `translated_byte_buffer` 写入 `TimeVal`，跨页安全。
- `sys_trace`：`Read`/`Write` 通过当前任务页表翻译用户虚拟地址，检查 `U` 与 `R`/`W` 权限；`Syscall` 返回当前任务的系统调用计数。计数在 `trap_handler` 的 `UserEnvCall` 分支递增，包含本次查询。
- `sys_mmap`：校验 `start` 页对齐、`len > 0`、`prot` 合法且不覆盖已有映射，按 `prot` 构造含 `U` 的 `MapPermission`，插入 `Framed` 映射区。
- `sys_munmap`：校验页对齐，解除指定区间映射，并把被部分解除的 `MapArea` 拆成左右两段以保留其余映射和页帧所有权。
- `sys_sbrk`：通过 `shrink_to` / `append_to` 调整堆区。

## 测试与结果

本地 `make -C ci-user test CHAPTER=4` 通过，包含 ch3 原有测试以及：

- `ch4_mmap0` / `ch4_mmap3`：合法 `mmap` 可读写，未对齐地址、非法 `prot` 与重叠映射均返回 -1。
- `ch4_mmap1` / `ch4_mmap2`：只读映射写触发 `StorePageFault`，只写映射读触发 `LoadPageFault`，应用被内核终止。
- `ch4_unmap` / `ch4_unmap2`：部分解除映射与重叠区间重新映射正常，未对齐的 `munmap` 返回 -1。
- `ch4_trace1`：`trace_read` / `trace_write` 能读写用户栈变量，内核地址与非法地址返回 -1；只读映射可 trace 读、不可写；`munmap` 后不可访问。
- `ch4b_sbrk`：堆区扩张与回收正常，访问已释放页触发缺页异常。
