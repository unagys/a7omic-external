use std::ffi::c_void;
use std::mem::size_of;
use std::sync::OnceLock;

#[repr(C)]
#[derive(Default)]
struct Region {
    allocation_base: usize,
    allocation_protect: u32,
    flags: u32,
    region_size: usize,
    commit_size: usize,
}

#[repr(C)]
struct Page {
    address: usize,
    flags: usize,
}

#[repr(C)]
#[derive(Default)]
struct SystemInfo {
    architecture: u16,
    reserved: u16,
    page_size: u32,
    minimum: usize,
    maximum: usize,
    processor_mask: usize,
    processors: u32,
    processor_type: u32,
    allocation_granularity: u32,
    processor_level: u16,
    processor_revision: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "K32QueryWorkingSetEx"]
    fn query_pages(process: *mut c_void, pages: *mut c_void, bytes: u32) -> i32;
    #[link_name = "GetSystemInfo"]
    fn system_info(info: *mut SystemInfo);
}

#[link(name = "onecore")]
unsafe extern "system" {
    #[link_name = "QueryVirtualMemoryInformation"]
    fn query_region(
        process: *mut c_void,
        address: *const c_void,
        class: u32,
        info: *mut c_void,
        bytes: usize,
        returned: *mut usize,
    ) -> i32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    #[link_name = "NtWriteVirtualMemory"]
    fn write_memory(
        process: *mut c_void,
        address: *mut c_void,
        buffer: *const c_void,
        bytes: usize,
        written: *mut usize,
    ) -> i32;
}

/**begin current private page checks */
pub(super) fn check(
    process: *mut c_void,
    address: usize,
    count: usize,
    writable: bool,
) -> Result<(), String> {
    static __page_size: OnceLock<usize> = OnceLock::new();
    let page_size = *__page_size.get_or_init(|| {
        let mut info = SystemInfo::default();
        // the native output has the current x64 SDK layout and remains live for the call.
        unsafe {
            system_info(&mut info);
        }
        info.page_size as usize
    });
    if process.is_null()
        || address < 0x10000
        || count == 0
        || count > 4096
        || page_size < 4096
        || !page_size.is_power_of_two()
    {
        return Err("private data range is invalid".into());
    }
    let end = address
        .checked_add(count)
        .ok_or("private data address overflow")?;
    let mut region = Region::default();
    let mut returned = 0;
    // query current allocation ownership; allocation protection is not page protection.
    let ok = unsafe {
        query_region(
            process,
            address as *const c_void,
            0,
            (&mut region as *mut Region).cast(),
            size_of::<Region>(),
            &mut returned,
        )
    };
    if ok == 0 || returned != size_of::<Region>() {
        return Err(format!(
            "private allocation query failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if region.flags & 0x3f != 1
        || address < region.allocation_base
        || region.commit_size < count
        || region
            .allocation_base
            .checked_add(region.region_size)
            .is_none_or(|limit| end > limit)
    {
        return Err("memory is not private committed data".into());
    }
    let mut pages = [
        Page { address, flags: 0 },
        Page {
            address: end - 1,
            flags: 0,
        },
    ];
    let count = if address / page_size == (end - 1) / page_size {
        1
    } else {
        2
    };
    // the bounded range covers at most two host pages; protections are never changed.
    let ok = unsafe {
        query_pages(
            process,
            pages.as_mut_ptr().cast(),
            (count * size_of::<Page>()) as u32,
        )
    };
    if ok == 0 {
        return Err(format!(
            "private page query failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    for page in &pages[..count] {
        let protection = (page.flags >> 4) & 0x7ff;
        if page.flags & 1 == 0
            || page.flags & (1usize << 31) != 0
            || !matches!(protection, 0x02 | 0x04)
            || (writable && protection != 0x04)
        {
            return Err("private data page is absent or has an unexpected protection".into());
        }
    }
    Ok(())
}

/**begin checked private data write */
pub(super) fn write(process: *mut c_void, address: usize, bytes: &[u8]) -> Result<(), String> {
    check(process, address, bytes.len(), true)?;
    let mut written = 0;
    // the kernel still checks the process rights and range; no protection fallback is used.
    let status = unsafe {
        write_memory(
            process,
            address as *mut c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut written,
        )
    };
    if status < 0 || written != bytes.len() {
        return Err(format!(
            "private data write failed: NTSTATUS=0x{:08x}, bytes={written}/{}",
            status as u32,
            bytes.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "__pages_tests.rs"]
mod tests;
