use crate::{model::Settings, tools::execute};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

/// Lazy, serial child in the workflow's existing cancellation process group.
pub(crate) struct EngineSession {
    child: Option<Session>,
    enabled: bool,
}

struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl EngineSession {
    pub fn new(enabled: bool, settings: &Settings) -> Self {
        let env_enabled = std::env::var_os("METIS_MODEL_REUSE").is_some_and(|v| v == "1");
        Self {
            child: None,
            enabled: enabled && (settings.reuse_model || env_enabled),
        }
    }

    pub fn execute(
        &mut self,
        settings: &Settings,
        mut cmd: Command,
        stage: &str,
    ) -> Result<(), String> {
        if !self.enabled {
            return execute(&mut cmd, stage);
        }
        // An older engine can still receive its normal OS-native argv, including
        // paths that cannot be represented by this UTF-8 protocol.
        let mut args = cmd.get_args();
        if args.next().is_none_or(|arg| arg != "generate") {
            return execute(&mut cmd, stage);
        }
        let Some(args) = args.map(|arg| arg.to_str()).collect::<Option<Vec<_>>>() else {
            self.child.take();
            return execute(&mut cmd, stage);
        };
        if args.is_empty()
            || args.len() > 256
            || args.iter().map(|s| s.len()).sum::<usize>() > 1024 * 1024
        {
            self.child.take();
            return execute(&mut cmd, stage);
        }
        if self.child.is_none() {
            self.child = Session::start(settings);
            if self.child.is_none() {
                self.enabled = false;
                return execute(&mut cmd, stage);
            }
        }
        let Some(session) = self.child.as_mut() else {
            self.enabled = false;
            return execute(&mut cmd, stage);
        };
        session
            .request(&args)
            .map_err(|e| tr!("common.stage_error", @stage = stage, @detail = e))
    }
}

impl Session {
    fn start(settings: &Settings) -> Option<Self> {
        let mut child = Command::new(&settings.engine)
            .arg("metis-local-session-v1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut output = BufReader::new(child.stdout.take()?);
        let (send, recv) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut hello = String::new();
            if output.read_line(&mut hello).is_ok() && hello.trim_end() == "METIS_LOCAL_SESSION_V1"
            {
                let _ = send.send(output);
            }
        });
        match recv.recv_timeout(Duration::from_secs(2)) {
            Ok(output) => Some(Self { child, output }),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                None
            }
        }
    }

    fn request(&mut self, args: &[&str]) -> std::io::Result<()> {
        let Some(input) = self.child.stdin.as_mut() else {
            return Err(std::io::Error::other(
                "local engine session stdin is closed",
            ));
        };
        input.write_all(&(args.len() as u32).to_le_bytes())?;
        for arg in args {
            input.write_all(&(arg.len() as u32).to_le_bytes())?;
            input.write_all(arg.as_bytes())?;
        }
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line)? == 0 {
                let status = self.child.wait()?;
                return Err(std::io::Error::other(format!(
                    "local engine session ended: {status}"
                )));
            }
            if line.trim_end() == "METIS_LOCAL_OK_V1" {
                return Ok(());
            }
            if let Some(detail) = line.strip_prefix("METIS_LOCAL_ERROR_V1 ") {
                return Err(std::io::Error::other(detail.trim_end().to_owned()));
            }
            print!("{line}");
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // No request is in flight when this owner drops. Kill and reap even
        // if the external runner ignores EOF; never leave models resident.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_requires_the_setting_or_environment() {
        let enabled = Settings {
            reuse_model: true,
            ..Default::default()
        };
        assert!(EngineSession::new(true, &enabled).enabled);
        assert!(!EngineSession::new(false, &enabled).enabled);
        if std::env::var_os("METIS_MODEL_REUSE").is_none() {
            assert!(!EngineSession::new(true, &Settings::default()).enabled);
        }
    }

    #[test]
    fn missing_session_handshake_falls_back_to_native_joint_command() {
        let settings = Settings {
            engine: "/usr/bin/true".into(),
            reuse_model: true,
            ..Default::default()
        };
        let mut session = EngineSession::new(true, &settings);
        let mut cmd = Command::new(&settings.engine);
        cmd.args([
            "generate",
            "--metis-joint-window",
            "22",
            "--metis-overlap",
            "5",
        ]);
        session.execute(&settings, cmd, "joint").unwrap();
        assert!(!session.enabled && session.child.is_none());
    }

    #[test]
    fn one_child_accepts_multiple_requests_and_reports_errors() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", r#"
                for result in METIS_LOCAL_OK_V1 METIS_LOCAL_OK_V1 'METIS_LOCAL_ERROR_V1 fixture error'; do
                    dd bs=1 count=9 of=/dev/null 2>/dev/null || exit 1
                    printf '%s\n' "$result"
                done
            "#])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut session = Session { child, output };
        session.request(&["a"]).unwrap();
        session.request(&["b"]).unwrap();
        assert_eq!(
            session.request(&["c"]).unwrap_err().to_string(),
            "fixture error"
        );
    }
}
