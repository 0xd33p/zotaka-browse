const BPF_LD_W_ABS: u16 = 0x20;
const BPF_JMP_JEQ_K: u16 = 0x15;
const BPF_RET_K: u16 = 0x06;
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
const EPERM: u32 = 1;

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH: u32 = 0xC000_00B7;

fn denied_syscalls() -> Vec<u32> {
    let mut calls = vec![
        libc::SYS_execve as u32,
        libc::SYS_execveat as u32,
        libc::SYS_clone as u32,
        libc::SYS_clone3 as u32,
        libc::SYS_ptrace as u32,
        libc::SYS_process_vm_readv as u32,
        libc::SYS_process_vm_writev as u32,
        libc::SYS_socket as u32,
        libc::SYS_socketpair as u32,
        libc::SYS_connect as u32,
        libc::SYS_bind as u32,
        libc::SYS_listen as u32,
        libc::SYS_accept as u32,
        libc::SYS_accept4 as u32,
        libc::SYS_sendto as u32,
        libc::SYS_recvfrom as u32,
        libc::SYS_sendmsg as u32,
        libc::SYS_recvmsg as u32,
        libc::SYS_mount as u32,
        libc::SYS_umount2 as u32,
        libc::SYS_pivot_root as u32,
        libc::SYS_chroot as u32,
        libc::SYS_unshare as u32,
        libc::SYS_setns as u32,
        libc::SYS_open_by_handle_at as u32,
        libc::SYS_name_to_handle_at as u32,
        libc::SYS_io_uring_setup as u32,
        libc::SYS_bpf as u32,
        libc::SYS_userfaultfd as u32,
        libc::SYS_keyctl as u32,
        libc::SYS_add_key as u32,
        libc::SYS_request_key as u32,
        libc::SYS_kexec_load as u32,
        libc::SYS_reboot as u32,
        libc::SYS_init_module as u32,
        libc::SYS_finit_module as u32,
        libc::SYS_delete_module as u32,
        libc::SYS_setuid as u32,
        libc::SYS_setgid as u32,
        libc::SYS_setreuid as u32,
        libc::SYS_setregid as u32,
        libc::SYS_setresuid as u32,
        libc::SYS_setresgid as u32,
        libc::SYS_setgroups as u32,
        libc::SYS_capset as u32,
        libc::SYS_mknod as u32,
        libc::SYS_mknodat as u32,
        libc::SYS_memfd_create as u32,
    ];
    #[cfg(target_arch = "x86_64")]
    {
        calls.push(libc::SYS_fork as u32);
        calls.push(libc::SYS_vfork as u32);
    }
    calls
}

fn instructions() -> Vec<libc::sock_filter> {
    let mut program = vec![
        stmt(BPF_LD_W_ABS, 4),
        jump(BPF_JMP_JEQ_K, AUDIT_ARCH, 1, 0),
        ret(SECCOMP_RET_ERRNO | EPERM),
        stmt(BPF_LD_W_ABS, 0),
    ];
    for syscall in denied_syscalls() {
        program.push(jump(BPF_JMP_JEQ_K, syscall, 0, 1));
        program.push(ret(SECCOMP_RET_ERRNO | EPERM));
    }
    program.push(ret(SECCOMP_RET_ALLOW));
    program
}

fn stmt(code: u16, k: u32) -> libc::sock_filter {
    libc::sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

fn jump(code: u16, k: u32, jt: u8, jf: u8) -> libc::sock_filter {
    libc::sock_filter { code, jt, jf, k }
}

fn ret(value: u32) -> libc::sock_filter {
    stmt(BPF_RET_K, value)
}

pub fn install() -> bool {
    let program = instructions();
    let filter = libc::sock_fprog {
        len: program.len() as u16,
        filter: program.as_ptr() as *mut libc::sock_filter,
    };
    let result = unsafe {
        libc::prctl(
            libc::PR_SET_SECCOMP,
            libc::SECCOMP_MODE_FILTER,
            &filter as *const libc::sock_fprog,
            0,
            0,
        )
    };
    result == 0
}
