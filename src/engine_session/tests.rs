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
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", r#"
            echo METIS_LOCAL_SESSION_V1
            for result in METIS_LOCAL_OK_V1 METIS_LOCAL_OK_V1 'METIS_LOCAL_ERROR_V1 fixture error'; do
                dd bs=1 count=9 of=/dev/null 2>/dev/null || exit 1
                printf '%s\n' "$result"
            done
        "#]);
    let mut session = Session::spawn(cmd, true, HANDSHAKE_TIMEOUT).unwrap();
    session.request(&["a"], |_| Ok(())).unwrap();
    session.request(&["b"], |_| Ok(())).unwrap();
    assert_eq!(
        session.request(&["c"], |_| Ok(())).unwrap_err().to_string(),
        "fixture error"
    );
}

fn shell(body: &str) -> Command {
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", body]);
    cmd
}

#[test]
fn incomplete_handshake_is_bounded_and_response_timeout_is_cleared() {
    let start = std::time::Instant::now();
    let hung = shell("printf METIS_LOCAL; exec sleep 5");
    assert!(Session::spawn(hung, true, Duration::from_millis(100)).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    let session = Session::spawn(
        shell(r"printf 'METIS_LOCAL_SESSION_V1\r\n'; exec sleep 5"),
        true,
        HANDSHAKE_TIMEOUT,
    )
    .unwrap();
    assert_eq!(session.output.get_ref().read_timeout().unwrap(), None);
}

#[test]
fn closing_only_stdout_fails_without_waiting_for_exit_or_replaying() {
    let mut cmd = Command::new("/usr/bin/true");
    cmd.args(["generate", "a"]);
    let runner = shell(
        "echo METIS_LOCAL_SESSION_V1; dd bs=1 count=9 of=/dev/null 2>/dev/null; exec 1>&-; exec sleep 5",
    );
    let mut local = EngineSession {
        enabled: true,
        socket: None,
        child: Some(Session::spawn(runner, true, HANDSHAKE_TIMEOUT).unwrap()),
    };
    let start = std::time::Instant::now();
    assert!(local.execute(&Settings::default(), cmd, "test").is_err());
    assert!(local.child.is_none());
    assert!(start.elapsed() < Duration::from_secs(2));
}

fn fixture_engine() -> Settings {
    let id = NEXT_SOCK_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("metis-resident-{}-{id}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let engine = dir.join("engine");
    fs::write(
        &engine,
        r#"#!/usr/bin/env python3
import os, struct, subprocess, sys
if sys.argv[1:] != ["metis-local-session-v1"]:
    sys.exit(2)
print("METIS_LOCAL_SESSION_V1", flush=True)
def number():
    raw = sys.stdin.buffer.read(4)
    if not raw:
        sys.exit(0)
    return struct.unpack("<I", raw)[0]
count = 0
while True:
    argc = number()
    args = [sys.stdin.buffer.read(number()).decode() for _ in range(argc)]
    if args == ["block"]:
        child = subprocess.Popen(["sleep", "5"])
        print(os.getpid(), child.pid, flush=True)
        child.wait()
    count += 1
    if args != ["--seed", str(count)]:
        print("METIS_LOCAL_ERROR_V1 unexpected request or new process", flush=True)
        sys.exit(1)
    print(f"served {count} {' '.join(args)}", flush=True)
    print("METIS_LOCAL_OK_V1", flush=True)
"#,
    )
    .unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
    Settings {
        engine,
        models: dir,
        reuse_model: true,
        ..Default::default()
    }
}

fn resident_fixture() -> ResidentSession {
    let settings = fixture_engine();
    let resident = ResidentSession::start(
        &settings,
        vec![FileIdentity::read(settings.engine.clone()).unwrap()],
    )
    .unwrap();
    fs::remove_dir_all(settings.models).unwrap();
    assert!(resident.running());
    resident
}

#[test]
fn resident_restarts_on_same_path_replacement_and_releases_on_missing_input() {
    let settings = fixture_engine();
    let root = &settings.models;
    let lora = root.join("first.safetensors");
    let extra = root.join("extra.safetensors");
    let mut request = Request {
        lora_enabled: true,
        lora: Some(lora.clone()),
        ..Default::default()
    };
    request.advanced.extra_loras = vec![(extra.clone(), 0.5)];
    for path in backend::components(&settings, &request)
        .into_iter()
        .map(|p| root.join(p))
        .chain([lora.clone(), extra.clone()])
    {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    let mut slot = None;
    let mut prepare = |r: &Request| {
        ResidentSession::prepare(&mut slot, &settings, r);
        slot.as_ref().map(|s| s.socket_path().to_owned())
    };
    let mut sock = prepare(&request).unwrap();
    request.seed = request.seed.wrapping_add(1);
    request.prompt = "new prompt".into();
    assert_eq!(prepare(&request).unwrap(), sock);
    for path in [
        root.join(backend::FL),
        root.join(backend::TE),
        lora,
        extra.clone(),
        settings.engine.clone(),
    ] {
        let tmp = root.join("new");
        fs::copy(&path, &tmp).unwrap();
        fs::rename(tmp, &path).unwrap();
        let next = prepare(&request).unwrap();
        assert_ne!(sock, next, "{}", path.display());
        assert!(!sock.exists());
        sock = next;
    }
    for timed in [true, false] {
        request.advanced.duration_seconds = timed.then_some(5);
        request.mode = if timed {
            crate::model::Mode::TextVideo
        } else {
            crate::model::Mode::LongClip
        };
        request.advanced.joint_window = false;
        let before = prepare(&request).unwrap();
        let replacement = root.join("new-adapter");
        fs::copy(&extra, &replacement).unwrap();
        fs::rename(replacement, &extra).unwrap();
        sock = prepare(&request).unwrap();
        assert_ne!(sock, before, "derived shot reused a replaced adapter");
        assert!(!before.exists());
    }
    fs::remove_file(extra).unwrap();
    assert!(prepare(&request).is_none());
    assert!(!sock.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resident_session_forwards_multiple_socket_clients_to_one_engine() {
    let resident = resident_fixture();
    let sock = resident.socket_path().to_owned();
    let mut truncated = UnixStream::connect(&sock).unwrap();
    truncated.write_all(&[1]).unwrap();
    drop(truncated);
    let start = std::time::Instant::now();
    for i in 1..=32 {
        request_over_socket(resident.socket_path(), &["--seed", &i.to_string()]).unwrap();
    }
    eprintln!("32 serial fixture requests took {:?}", start.elapsed());
    drop(resident);
    assert!(!sock.exists());
}

#[test]
fn closing_resident_interrupts_a_partial_frame() {
    let resident = resident_fixture();
    let mut client = UnixStream::connect(resident.socket_path()).unwrap();
    client.write_all(&[1]).unwrap();
    let start = std::time::Instant::now();
    while resident.control.lock().unwrap().client.is_none() {
        assert!(start.elapsed() < Duration::from_secs(2));
        thread::yield_now();
    }
    drop(resident);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn cancelling_a_blocked_request_reaps_engine_and_stops_descendants() {
    let resident = resident_fixture();
    let mut client = UnixStream::connect(resident.socket_path()).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write_frame(&mut client, &["block"]).unwrap();
    let mut pids = String::new();
    BufReader::new(client).read_line(&mut pids).unwrap();
    assert_eq!(pids.split_whitespace().count(), 2);
    let start = std::time::Instant::now();
    resident.kill_child();
    drop(resident);
    for pid in pids.split_whitespace() {
        while Command::new("/bin/kill")
            .args(["-0", pid])
            .output()
            .unwrap()
            .status
            .success()
        {
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "surviving pid {pid}"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn timed_and_relay_identity_use_the_effective_adapters_and_recipe() {
    let settings = fixture_engine();
    let root = &settings.models;
    let extra = root.join("extra.safetensors");
    let mut request = Request {
        lora_enabled: true,
        lora: Some(root.join("disabled.safetensors")),
        ..Default::default()
    };
    request.advanced.lora_scale = Some(0.0);
    request.advanced.extra_loras = vec![(extra.clone(), 0.75)];
    for path in backend::components(&settings, &request)
        .into_iter()
        .chain([backend::FAST_V2, backend::PIH3_DWD])
        .map(|p| root.join(p))
        .chain([extra.clone()])
    {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    let files = |r: &Request| {
        session_files(&settings, r)
            .unwrap()
            .into_iter()
            .map(|f| f.path)
            .collect::<Vec<_>>()
    };
    let expected = files(&request);
    assert!(expected.contains(&extra));
    request.advanced.duration_seconds = Some(5);
    assert_eq!(files(&request), expected);
    let mut relay = request.clone();
    relay.mode = Mode::LongClip;
    relay.advanced.duration_seconds = None;
    assert_eq!(files(&relay), expected);
    request = Request {
        frames: 120,
        steps: 8,
        ..Default::default()
    };
    request.advanced.duration_seconds = Some(5);
    request.advanced.fasth3_v2 = true;
    assert!(files(&request).contains(&root.join(backend::FAST_V2)));
    request.steps = 4;
    request.advanced.fasth3_v2 = false;
    request.advanced.pih3_dwd = true;
    assert!(files(&request).contains(&root.join(backend::PIH3_DWD)));
    fs::remove_dir_all(root).unwrap();
}
