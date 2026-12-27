//! Process management syscalls
use crate::config::{PAGE_SIZE, PAGE_SIZE_BITS, TRAMPOLINE};
use crate::mm::{translated_byte_buffer, MapPermission, PageTable, PTEFlags, VirtAddr};
use crate::task::{
    change_program_brk, current_user_token, exit_current_and_run_next, get_syscall_count, mmap,
    munmap, suspend_current_and_run_next,
};
use crate::timer::get_time_us;

const TRACE_READ: usize = 0;
const TRACE_WRITE: usize = 1;
const TRACE_SYSCALL: usize = 2;
const PROT_READ: usize = 1;
const PROT_WRITE: usize = 2;
const PROT_EXEC: usize = 4;

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// get time with second and microsecond
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    let us = get_time_us();
    let tv = TimeVal {
        sec: us / 1_000_000,
        usec: us % 1_000_000,
    };
    let bytes = unsafe {
        core::slice::from_raw_parts(
            &tv as *const TimeVal as *const u8,
            core::mem::size_of::<TimeVal>(),
        )
    };
    let buffers = translated_byte_buffer(current_user_token(), ts as *const u8, bytes.len());
    let mut copied = 0;
    for buf in buffers {
        let n = buf.len().min(bytes.len() - copied);
        buf[..n].copy_from_slice(&bytes[copied..copied + n]);
        copied += n;
    }
    0
}

fn user_byte_ptr(token: usize, vaddr: usize, need_write: bool) -> Option<*mut u8> {
    if vaddr >= (1 << 38) {
        return None;
    }
    let va = VirtAddr::from(vaddr);
    let page_table = PageTable::from_token(token);
    let pte = page_table.translate(va.floor())?;
    if !pte.is_valid() || !pte.flags().contains(PTEFlags::U) || !pte.readable() {
        return None;
    }
    if need_write && !pte.writable() {
        return None;
    }
    Some((pte.ppn().0 << PAGE_SIZE_BITS | va.page_offset()) as *mut u8)
}

/// trace memory and syscall counts
pub fn sys_trace(trace_request: usize, id: usize, data: usize) -> isize {
    match trace_request {
        TRACE_READ => match user_byte_ptr(current_user_token(), id, false) {
            Some(ptr) => unsafe { core::ptr::read_volatile(ptr) as isize },
            None => -1,
        },
        TRACE_WRITE => match user_byte_ptr(current_user_token(), id, true) {
            Some(ptr) => {
                unsafe { core::ptr::write_volatile(ptr, data as u8) };
                0
            }
            None => -1,
        },
        TRACE_SYSCALL => get_syscall_count(id),
        _ => -1,
    }
}

/// map a framed virtual memory range
pub fn sys_mmap(start: usize, len: usize, port: usize) -> isize {
    if len == 0
        || start % PAGE_SIZE != 0
        || port == 0
        || (port & !(PROT_READ | PROT_WRITE | PROT_EXEC)) != 0
    {
        return -1;
    }
    let end = match start.checked_add(len) {
        Some(end) if end <= TRAMPOLINE => end,
        _ => return -1,
    };
    let mut permission = MapPermission::U;
    if port & PROT_READ != 0 {
        permission |= MapPermission::R;
    }
    if port & PROT_WRITE != 0 {
        permission |= MapPermission::W;
    }
    if port & PROT_EXEC != 0 {
        permission |= MapPermission::X;
    }
    if mmap(start, end, permission) {
        0
    } else {
        -1
    }
}

/// unmap a virtual memory range
pub fn sys_munmap(start: usize, len: usize) -> isize {
    if len == 0 || start % PAGE_SIZE != 0 || len % PAGE_SIZE != 0 {
        return -1;
    }
    let end = match start.checked_add(len) {
        Some(end) if end <= TRAMPOLINE => end,
        _ => return -1,
    };
    munmap(start, end);
    0
}

/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
