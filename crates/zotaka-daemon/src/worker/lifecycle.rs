use crate::sandbox::reap_child;

use super::handle::WorkerHandle;

impl WorkerHandle {
    pub fn is_alive(&mut self) -> bool {
        if self.finished {
            return false;
        }
        let mut status = 0;
        let waited = unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
        if waited == 0 {
            return true;
        }
        self.finished = true;
        if let Some(leaf) = self.cgroup.take() {
            leaf.remove();
        }
        false
    }

    pub fn terminate(&mut self) {
        if self.finished {
            return;
        }
        unsafe {
            libc::kill(self.pid, libc::SIGKILL);
        }
        reap_child(self.pid);
        if let Some(leaf) = self.cgroup.take() {
            leaf.remove();
        }
        self.finished = true;
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.terminate();
    }
}

pub(super) fn describe_status(status: i32) -> String {
    if libc::WIFSIGNALED(status) {
        let signal = libc::WTERMSIG(status);
        format!("worker killed by signal {signal}")
    } else if libc::WIFEXITED(status) {
        format!("worker exited with code {}", libc::WEXITSTATUS(status))
    } else {
        "worker ended unexpectedly".to_owned()
    }
}
