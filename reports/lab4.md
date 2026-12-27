# lab4：文件系统

## 实验目标

在内核中接入 easy-fs 磁盘文件系统，提供文件描述符表与 `open` / `close` / `read` / `write` / `fstat` / `linkat` / `unlinkat` 系统调用，并从根目录中加载应用与 `initproc`。

## 实现内容

### 1. easy-fs 硬链接与回收

`DiskInode` 增加 `nlink` 字段，初始化为 1。`Inode` 增加 `get_inode_id`、`get_nlink`、`is_dir`、`link`、`unlink`：

- `link`：检查目录项中名字未占用，追加 `DirEntry(name, inode_id)`，并把目标 `DiskInode.nlink` 加 1。
- `unlink`：找到目标目录项，用最后一项覆盖它并缩小目录长度；目标 `nlink` 减 1，减到 0 时调用 `clear_size` 回收全部数据块和间接块，再由 `EasyFileSystem::dealloc_inode` 释放 inode 位图位。

`EasyFileSystem` 增加 `get_inode_id`（由块号与块内偏移反算 inode 号）和 `dealloc_inode`。

### 2. 内核文件层

`File` trait 增加 `stat` 默认方法。`OSInode` 实现 `stat`，返回 `dev = 0`、`ino = inode_id`、`mode = FILE/DIR`、`nlink`。`inode.rs` 导出 `link_file` 与 `unlink_file`。

`TaskControlBlockInner` 的 `fd_table` 初始为 stdin/stdout/stderr；`fork` 复制 fd 表（共享同一 `Arc<dyn File>`，文件偏移随 inode 共享）；`spawn` 从 ELF 建立新进程并初始化标准 fd。

### 3. 系统调用

- `fstat`：按 fd 取 `file.stat()`，用 `translated_byte_buffer` 跨页写入 `Stat`，普通文件返回 0，非法 fd 或 stdin/stdout 返回 -1。
- `linkat` / `unlinkat`：翻译用户路径字符串后调用 `link_file` / `unlink_file`。
- `get_time`、`mmap`、`munmap`、`spawn`、`set_priority` 与 stride 调度从前一章迁移，其中 `spawn` 和 `exec` 改为从 easy-fs 根目录读取应用 ELF。

## 测试与结果

本地 `make -C ci-user test CHAPTER=6` 通过，包含 ch5 原有测试以及：

- `ch6_file0`：创建、写入、关闭后重新打开读取，内容一致。
- `ch6_file1`：`fstat` 返回 `StatMode::FILE` 与 `nlink = 1`。
- `ch6_file2`：多次 `link` 后 `nlink = 4`，`unlink` 后逐步降到 1，通过保留链接仍能读到数据，且 `dev` / `ino` 不变。
- `ch6_file3`：10 轮 `open(CREATE|WRONLY)` + 大量写入 + `unlink`，验证数据块与 inode 正常回收，随后 `open(RDONLY)` 返回 -1。
