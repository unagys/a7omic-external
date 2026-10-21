use super::*;

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "VirtualAlloc"]
    fn allocate(address: *mut c_void, bytes: usize, kind: u32, protection: u32) -> *mut c_void;

    #[link_name = "VirtualFree"]
    fn release(address: *mut c_void, bytes: usize, kind: u32) -> i32;

    #[link_name = "VirtualProtect"]
    fn protect(address: *mut c_void, bytes: usize, protection: u32, old: *mut u32) -> i32;

    #[link_name = "GetCurrentProcess"]
    fn current_process() -> *mut c_void;
}

struct Pages(*mut c_void);

impl Drop for Pages {
    fn drop(&mut self) {

        // only the fixture's own allocation is released.
        unsafe {
            release(self.0, 0, 0x8000);
        }

    }
}

#[test]
fn native_data_write_preserves_neighbor_bytes_and_rejects_read_only_pages() {

    let pages = Pages(unsafe { allocate(std::ptr::null_mut(), 8192, 0x3000, 0x04) });
    assert!(!pages.0.is_null());
    let address = pages.0 as usize;
    let process = unsafe { current_process() };
    // this memory belongs to the test process and is committed for the fixture's lifetime.
    unsafe {
        std::ptr::write_bytes(pages.0.cast::<u8>(), 0x5a, 8192);
    }
    write(process, address + 16, &[0xab; 12]).unwrap();
    let bytes = unsafe { std::slice::from_raw_parts(pages.0.cast::<u8>(), 32) };
    assert_eq!(&bytes[..16], &[0x5a; 16]);
    assert_eq!(&bytes[16..28], &[0xab; 12]);
    assert_eq!(&bytes[28..], &[0x5a; 4]);
    let mut old = 0;
    // protection changes are restricted to the local test's second page.
    assert_ne!(
        unsafe { protect((address + 4096) as *mut c_void, 4096, 0x02, &mut old) },
        0
    );
    assert!(check(process, address + 4096, 12, false).is_ok());
    assert!(write(process, address + 4096, &[1; 12]).is_err());
    assert!(write(process, address + 4092, &[1; 12]).is_err());
    assert_eq!(unsafe { *((address + 4096) as *const u8) }, 0x5a);
    assert_ne!(
        unsafe { protect((address + 4096) as *mut c_void, 4096, 0x104, &mut old) },
        0
    );
    assert!(check(process, address + 4096, 12, false).is_err());
    assert_ne!(
        unsafe { protect((address + 4096) as *mut c_void, 4096, 0x01, &mut old) },
        0
    );
    assert!(check(process, address + 4096, 12, false).is_err());
    assert!(write(process, usize::MAX - 2, &[1; 12]).is_err());

}
