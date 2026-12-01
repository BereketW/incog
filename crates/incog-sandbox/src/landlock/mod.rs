//! Runtime Landlock ABI detection using LANDLOCK_CREATE_RULESET_VERSION.
pub fn abi_version() -> Option<u32> {
    let version = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<libc::c_void>(),
            0,
            1,
        )
    };
    (version > 0).then_some(version as u32)
}
pub fn is_available() -> bool {
    abi_version().is_some()
}
