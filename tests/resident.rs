//! Exercise the actual workflow subprocess with a listening session fixture.
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    process::Command,
    time::{Duration, Instant},
};

fn number(stream: &mut UnixStream) -> usize {
    let mut word = [0; 4];
    stream.read_exact(&mut word).unwrap();
    u32::from_le_bytes(word) as usize
}

#[test]
fn manual_h3_video_routes_to_resident_without_replaying_engine_failures() {
    let dir = std::env::temp_dir().join(format!("mh3-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let sock = dir.join("s");
    let server = UnixListener::bind(&sock).unwrap();
    server.set_nonblocking(true).unwrap();
    let settings =
        json!({"engine":"/usr/bin/false", "models":dir,"outputs":dir,"reuse_model":true});
    let weights: Vec<Value> =
        serde_json::from_str(include_str!("../assets/checkpoints.json")).unwrap();
    for weight in weights {
        let path = dir.join(weight["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    let image = dir.join("frame.png");
    fs::write(&image, b"fixture").unwrap();
    for (i, mode) in ["TextVideo", "FirstLast", "Reference", "TextVideo"]
        .into_iter()
        .enumerate()
    {
        let session = dir.join(i.to_string());
        fs::create_dir(&session).unwrap();
        let out = session.join("result.mp4");
        let spec = session.join("workflow.json");
        let mut request = json!({"mode":mode, "prompt":"湖面", "width":672,"height":384,"frames":73,"steps":37,"seed":i,"fast":false,"references":[]});
        if mode == "FirstLast" {
            request["first"] = json!(image);
        }
        if mode == "Reference" {
            request["references"] = json!([image]);
        }
        fs::write(
            &spec,
            serde_json::to_vec(&json!([settings, request])).unwrap(),
        )
        .unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"))
            .env("METIS_SESSION_SOCK", &sock)
            .env_remove("METIS_DIT_PROFILE")
            .env("METIS_STUDIO_HOME", &dir)
            .arg("--local-workflow")
            .arg(&spec)
            .arg(&out)
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        let mut stream = loop {
            match server.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        child.try_wait().unwrap().is_none(),
                        "{mode} bypassed the session"
                    );
                    if Instant::now() >= end {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!("{mode} timed out");
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("{e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let argv: Vec<_> = (0..number(&mut stream))
            .map(|_| {
                let mut arg = vec![0; number(&mut stream)];
                stream.read_exact(&mut arg).unwrap();
                String::from_utf8(arg).unwrap()
            })
            .collect();
        let has = |k: &str, v: &str| argv.windows(2).any(|a| a == [k, v]);
        assert!(has("--steps", "37") && has("--seed", &i.to_string()) && has("--prompt", "湖面"));
        assert!(has("--out", out.to_str().unwrap()));
        assert_eq!(
            has("--first-frame", image.to_str().unwrap()),
            mode == "FirstLast"
        );
        assert_eq!(
            has("--reference", image.to_str().unwrap()),
            mode == "Reference"
        );
        if i == 3 {
            stream
                .write_all(b"METIS_LOCAL_ERROR_V1 fixture failure\n")
                .unwrap();
        } else {
            fs::write(&out, b"fixture").unwrap();
            stream.write_all(b"METIS_LOCAL_OK_V1\n").unwrap();
        }
        drop(stream);
        assert_eq!(child.wait().unwrap().success(), i != 3);
        assert_eq!(out.exists(), i != 3);
    }
    assert!(matches!(server.accept(), Err(e) if e.kind()==std::io::ErrorKind::WouldBlock));
    drop(server);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn profile_goes_direct_and_both_paths_preserve_stderr() {
    let dir = std::env::temp_dir().join(format!("mh3-diag-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let engine = dir.join("engine");
    fs::write(
        &engine,
        r#"#!/usr/bin/env python3
import os, sys, struct
def word():
    return struct.unpack("<I", sys.stdin.buffer.read(4))[0]
session = sys.argv[1] == "metis-local-session-v1"
if session:
    if os.environ.get("FIXTURE_LEGACY") == "1":
        sys.exit(2)
    print("METIS_LOCAL_SESSION_V1", flush=True)
    args = [sys.stdin.buffer.read(word()).decode() for _ in range(word())]
else:
    assert sys.argv[1] == "generate"
    args = sys.argv[2:]
print("diagnostic:" + sys.argv[1], file=sys.stderr, flush=True)
with open(args[args.index("--out")+1], "w") as out:
    out.write("fixture")
if session:
    print("METIS_LOCAL_OK_V1", flush=True)
"#,
    )
    .unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
    let weights: Vec<Value> =
        serde_json::from_str(include_str!("../assets/checkpoints.json")).unwrap();
    for weight in weights {
        let path = dir.join(weight["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    for (case, expected) in [
        ("session", "metis-local-session-v1"),
        ("profile", "generate"),
        ("legacy", "generate"),
        ("disconnected", "metis-local-session-v1"),
    ] {
        let work = dir.join(case);
        fs::create_dir(&work).unwrap();
        let spec = work.join("workflow.json");
        let out = work.join("result.mp4");
        fs::write(&spec, json!([
            {"engine":engine,"models":dir,"outputs":dir,"reuse_model":true},
            {"mode":"TextVideo","prompt":"lake","width":672,"height":384,"frames":73,"steps":37,"seed":1,"fast":false,"references":[]}
        ]).to_string()).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"));
        command
            .env_remove("METIS_SESSION_SOCK")
            .env_remove("METIS_SESSION_DIRECT");
        if case == "disconnected" {
            command.env("METIS_SESSION_SOCK", dir.join("gone.sock"));
        }
        let output = command
            .env("FIXTURE_LEGACY", if case == "legacy" { "1" } else { "0" })
            .env(
                "METIS_DIT_PROFILE",
                if case == "profile" { "1" } else { "0" },
            )
            .env("METIS_STUDIO_HOME", &dir)
            .arg("--local-workflow")
            .arg(&spec)
            .arg(&out)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success() && out.exists(), "{stderr}");
        assert!(
            stderr.contains(&format!("diagnostic:{expected}")),
            "{stderr}"
        );
        assert_eq!(
            stderr.contains("session fallback"),
            matches!(case, "legacy" | "disconnected"),
            "{case}: {stderr}"
        );
        assert_eq!(stderr.matches("diagnostic:").count(), 1);
        assert!(!stderr.contains("lake"));
        assert!(!String::from_utf8_lossy(&output.stdout).contains("diagnostic:"));
    }
    fs::remove_dir_all(dir).unwrap();
}
