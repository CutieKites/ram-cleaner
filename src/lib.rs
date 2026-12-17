#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

pub const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
pub const MEMORY_EMPTY_WORKING_SETS: i32 = 2;
pub const MEMORY_FLUSH_MODIFIED_LIST: i32 = 3;
pub const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
pub const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: i32 = 5;

const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
const TOKEN_QUERY: u32 = 0x0008;
const SE_PRIVILEGE_ENABLED: u32 = 0x00000002;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct LUID {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct LUID_AND_ATTRIBUTES {
    luid: LUID,
    attributes: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct TOKEN_PRIVILEGES {
    privilege_count: u32,
    privileges: [LUID_AND_ATTRIBUTES; 1],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MEMORYSTATUSEX {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtSetSystemInformation(
        system_information_class: i32,
        system_information: *mut i32,
        system_information_length: i32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn SetSystemFileCacheSize(
        minimum_file_cache_size: usize,
        maximum_file_cache_size: usize,
        flags: u32,
    ) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MEMORYSTATUSEX) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn GetLastError() -> u32;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(
        process_handle: *mut c_void,
        desired_access: u32,
        token_handle: *mut *mut c_void,
    ) -> i32;
    fn LookupPrivilegeValueW(
        lp_system_name: *const u16,
        lp_name: *const u16,
        lp_luid: *mut LUID,
    ) -> i32;
    fn AdjustTokenPrivileges(
        token_handle: *mut c_void,
        disable_all_privileges: i32,
        new_state: *const TOKEN_PRIVILEGES,
        buffer_length: u32,
        previous_state: *mut c_void,
        return_length: *mut u32,
    ) -> i32;
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MemoryStats {
    pub total_bytes: u64,
    pub avail_bytes: u64,
    pub load_pct: u32,
}

impl MemoryStats {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.avail_bytes)
    }
}

pub fn get_memory_stats() -> MemoryStats {
    unsafe {
        let mut mem: MEMORYSTATUSEX = zeroed();
        mem.dw_length = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            MemoryStats {
                total_bytes: mem.ull_total_phys,
                avail_bytes: mem.ull_avail_phys,
                load_pct: mem.dw_memory_load,
            }
        } else {
            MemoryStats::default()
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn enable_privilege(name: &str) -> bool {
    unsafe {
        let mut token: *mut c_void = null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return false;
        }

        let wide = to_wide_null(name);
        let mut luid = LUID::default();
        let ok = if LookupPrivilegeValueW(null(), wide.as_ptr(), &mut luid) != 0 {
            let tp = TOKEN_PRIVILEGES {
                privilege_count: 1,
                privileges: [LUID_AND_ATTRIBUTES {
                    luid,
                    attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut()) != 0
                && GetLastError() == 0
        } else {
            false
        };

        CloseHandle(token);
        ok
    }
}

pub fn run_memory_list_command(command: i32) -> Result<(), String> {
    enable_privilege("SeProfileSingleProcessPrivilege");
    let mut cmd = command;
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &mut cmd,
            size_of::<i32>() as i32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("NTSTATUS 0x{:08X}", status as u32))
    }
}

pub fn empty_system_working_set() -> Result<(), String> {
    enable_privilege("SeIncreaseQuotaPrivilege");
    let ok = unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) };
    if ok != 0 {
        Ok(())
    } else {
        let err = unsafe { GetLastError() };
        Err(format!("Win32 error {}", err))
    }
}

pub struct CleanStep {
    pub name: &'static str,
    pub result: Result<(), String>,
}

pub fn empty_all() -> Vec<CleanStep> {
    vec![
        CleanStep {
            name: "Empty Working Sets",
            result: run_memory_list_command(MEMORY_EMPTY_WORKING_SETS),
        },
        CleanStep {
            name: "Empty System Working Set",
            result: empty_system_working_set(),
        },
        CleanStep {
            name: "Empty Modified Page List",
            result: run_memory_list_command(MEMORY_FLUSH_MODIFIED_LIST),
        },
        CleanStep {
            name: "Empty Standby List",
            result: run_memory_list_command(MEMORY_PURGE_STANDBY_LIST),
        },
        CleanStep {
            name: "Empty Priority 0 Standby List",
            result: run_memory_list_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST),
        },
    ]
}
