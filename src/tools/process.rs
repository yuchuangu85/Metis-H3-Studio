use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn executable(p: &Path) -> bool {
    p.is_absolute()
        && p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn local_tool(name: &str) -> Result<PathBuf, String> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| executable(p))
        .ok_or_else(|| tr!("advanced.01", @name = name))
}

pub fn execute(c: &mut Command, stage: &str) -> Result<(), String> {
    let rc = c
        .stdin(Stdio::null())
        .status()
        .map_err(|e| tr!("common.stage_error", @stage = stage, @detail = e))?;
    if rc.success() {
        Ok(())
    } else {
        Err(tr!("common.stage_error", @stage = stage, @detail = rc))
    }
}
