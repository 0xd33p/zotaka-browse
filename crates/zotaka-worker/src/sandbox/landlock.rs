const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;
const ACCESS_FS_ABI1: u64 = 0x1fff;
const ACCESS_FS_REFER: u64 = 1 << 13;
const ACCESS_FS_TRUNCATE: u64 = 1 << 14;
const ACCESS_FS_IOCTL_DEV: u64 = 1 << 15;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
}

pub fn abi() -> Option<u32> {
    let result = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<RulesetAttr>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    if result > 0 {
        Some(result as u32)
    } else {
        None
    }
}

pub fn restrict() -> Option<u32> {
    let abi = abi()?;
    let attr = RulesetAttr {
        handled_access_fs: mask_for(abi),
    };
    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            std::mem::size_of::<RulesetAttr>(),
            0u32,
        )
    };
    if fd < 0 {
        return None;
    }
    let restricted = unsafe { libc::syscall(libc::SYS_landlock_restrict_self, fd, 0u32) };
    unsafe {
        libc::close(fd as i32);
    }
    if restricted == 0 { Some(abi) } else { None }
}

fn mask_for(abi: u32) -> u64 {
    let mut mask = ACCESS_FS_ABI1;
    if abi >= 2 {
        mask |= ACCESS_FS_REFER;
    }
    if abi >= 3 {
        mask |= ACCESS_FS_TRUNCATE;
    }
    if abi >= 5 {
        mask |= ACCESS_FS_IOCTL_DEV;
    }
    mask
}
