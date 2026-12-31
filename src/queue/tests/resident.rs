use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn failed_workflow_reaps_its_busy_resident_before_the_next_job() {
    let dir = Sandbox::new();
    let settings = Settings {
        engine: dir.0.join("engine"),
        outputs: dir.0.join("out"),
        models: dir.0.join("weights"),
        reuse_model: true,
        ..Default::default()
    };
    let request = Request::default();
    for name in backend::components(&settings, &request) {
        let path = settings.models.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    // Simulate the workflow process dying after the engine accepted the request.
    // Until the queue tears down the session, the engine is silent and busy.
    fs::write(
        &settings.engine,
        r#"#!/usr/bin/env python3
import os, socket, sys, time
if sys.argv[1] == 'metis-local-session-v1':
    print('METIS_LOCAL_SESSION_V1', flush=True)
    assert len(sys.stdin.buffer.read(9)) == 9
    print(os.getpid(), flush=True)
    time.sleep(30)
else:
    path = os.environ['METIS_SESSION_SOCK']
    client = socket.socket(socket.AF_UNIX)
    client.settimeout(3)
    client.connect(path)
    client.sendall(b'\x01\0\0\0\x01\0\0\0a')
    pid = client.makefile().readline().strip()
    with open(sys.argv[2], 'w') as log:
        print(path, pid, file=log)
    sys.exit(7)
"#,
    )
    .unwrap();
    fs::set_permissions(&settings.engine, fs::Permissions::from_mode(0o700)).unwrap();
    let q = Queue::open_with(dir.0.clone(), |s, r, _| {
        let mut cmd = Command::new(&s.engine);
        cmd.arg("--local-workflow").arg(s.outputs.join(&r.prompt));
        Ok(cmd)
    })
    .unwrap();
    let mut previous = None;
    for name in ["first", "second"] {
        let id = q
            .insert(
                settings.clone(),
                Request {
                    prompt: name.into(),
                    ..request.clone()
                },
            )
            .unwrap();
        let job = until(&q, &id, Status::Failed);
        let record = fs::read_to_string(settings.outputs.join(name))
            .unwrap_or_else(|_| panic!("{}", job.message));
        let (socket, pid) = record.trim().rsplit_once(' ').unwrap();
        assert!(
            !Path::new(socket).exists(),
            "resident socket left behind: {socket}"
        );
        assert!(
            !Command::new("/bin/kill")
                .args(["-0", pid])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert_ne!(previous.as_deref(), Some(socket));
        previous = Some(socket.to_owned());
    }
}
