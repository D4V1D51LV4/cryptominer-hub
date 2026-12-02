//! Execução controlada de processos mineradores.
//!
//! * Sem shell: o executável é chamado diretamente com uma lista fixa de argumentos.
//! * Windows: o processo entra em um Job Object com KILL_ON_JOB_CLOSE, então ele
//!   termina junto com o aplicativo, mesmo em caso de fechamento inesperado.
//! * Linux: PR_SET_PDEATHSIG garante o encerramento se o aplicativo morrer.
//! * A saída do minerador é guardada (últimas linhas) para exibição e diagnóstico.

use crate::MResult;
use std::collections::VecDeque;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

pub type LogBuffer = Arc<Mutex<VecDeque<String>>>;
const MAX_LINES: usize = 1000;

pub fn new_log_buffer() -> LogBuffer {
    Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LINES)))
}

pub fn push_log(buf: &LogBuffer, line: String) {
    let mut b = buf.lock().unwrap();
    if b.len() >= MAX_LINES {
        b.pop_front();
    }
    b.push_back(line);
}

#[cfg(windows)]
mod job {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::*;

    pub struct Job(HANDLE);
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub fn kill_on_close() -> Option<Job> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(h);
                    return None;
                }
                Some(Job(h))
            }
        }
        pub fn assign(&self, process: HANDLE) -> bool {
            unsafe { AssignProcessToJobObject(self.0, process) != 0 }
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub struct MinerProcess {
    child: tokio::process::Child,
    pub pid: u32,
    #[cfg(windows)]
    _job: Option<job::Job>,
}

impl MinerProcess {
    pub fn spawn(exe: &Path, args: &[String], cwd: &Path, logs: LogBuffer) -> MResult<MinerProcess> {
        let mut cmd = tokio::process::Command::new(exe);
        cmd.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        #[cfg(windows)]
        {
            // Sem janela de console extra. O processo continua visível no Gerenciador
            // de Tarefas e o aplicativo mostra nome, versão, PID e a saída do minerador.
            cmd.creation_flags(0x0800_0000);
        }
        #[cfg(target_os = "linux")]
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child = cmd.spawn().map_err(|e| crate::friendly(e.into()))?;
        let pid = child.id().unwrap_or(0);

        #[cfg(windows)]
        let job = {
            let j = job::Job::kill_on_close();
            if let (Some(j), Some(h)) = (&j, child.raw_handle()) {
                j.assign(h as _);
            }
            j
        };

        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
            .into_iter()
            .flatten()
        {
            let logs = logs.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    push_log(&logs, l);
                }
            });
        }
        Ok(MinerProcess {
            child,
            pid,
            #[cfg(windows)]
            _job: job,
        })
    }

    /// `Some(código)` se o processo já terminou.
    pub fn try_exit(&mut self) -> Option<Option<i32>> {
        match self.child.try_wait() {
            Ok(Some(st)) => Some(st.code()),
            Ok(None) => None,
            Err(_) => Some(None),
        }
    }

    /// Encerra o processo: SIGTERM com prazo (Unix) e, se necessário, encerramento forçado.
    pub async fn terminate(&mut self, grace: Duration) {
        #[cfg(unix)]
        {
            if self.pid > 0 {
                unsafe {
                    libc::kill(self.pid as i32, libc::SIGTERM);
                }
                if tokio::time::timeout(grace, self.child.wait()).await.is_ok() {
                    return;
                }
            }
        }
        #[cfg(not(unix))]
        let _ = grace;
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
    }
}
