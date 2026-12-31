use super::*;
use crate::model::Mode;
use std::fs::File;

pub(super) mod lifecycle;

#[test]
fn pinned_manifest_and_mode_bundles() {
    let entries = catalog();
    assert_eq!(entries.len(), 14);
    assert!(entries.iter().any(|e| e.path == crate::backend::FV));
    assert!(entries.iter().any(|e| e.path == crate::backend::FAST_V2));
    for e in entries {
        assert!(
            e.bytes > 0
                && e.sha256.len() == 64
                && e.url.starts_with("https://huggingface.co/")
                && e.url.rsplit('/').next() == e.path.rsplit('/').next()
        );
        assert!(!e.path.contains(".."));
    }
    let root = std::env::temp_dir().join("metis-manifest-test-unused");
    assert_eq!(
        plan(
            &root,
            &Request {
                mode: Mode::TextVideo,
                fast: false,
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        4
    );
    assert_eq!(
        plan(
            &root,
            &Request {
                mode: Mode::FirstLast,
                fast: true,
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        5
    );
    assert_eq!(
        plan(
            &root,
            &Request {
                mode: Mode::Image,
                fast: false,
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        3
    );
}
#[test]
fn publish_only_matching_checksum_offline() {
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };
    let root = std::env::temp_dir().join(format!("metis-download-test-{}", std::process::id()));
    let stage = root.join(".metis-downloads");
    fs::create_dir_all(&stage).unwrap();
    let mut e = Entry {
        path: "weights/sample".into(),
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        url: String::new(),
    };
    let p = stage.join(format!("{}.part", e.sha256));
    fs::write(&p, b"bad").unwrap();
    let c = AtomicU8::new(0);
    assert!(transfer(&root, &[e.clone()], &c, &|_| {}).is_err());
    assert!(!root.join(&e.path).exists());
    fs::write(&p, b"abc").unwrap();
    let changes = Changes::default();
    let mut downloads = Downloads::new(changes.clone());
    downloads.start(root.clone(), vec![e.clone()]).unwrap();
    downloads.worker.take().unwrap().join().unwrap();
    assert!(!downloads.snapshot().active);
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(
        std::pin::pin!(changes.next()).poll(&mut cx),
        Poll::Ready(MODELS)
    );
    assert_eq!(fs::read(root.join(&e.path)).unwrap(), b"abc");
    e.url = "not used".into();
    assert!(transfer(&root, &[e], &c, &|_| {}).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn plan_reports_empty_destination_without_removing_it() {
    let root = std::env::temp_dir().join(format!("metis-download-dest-{}", std::process::id()));
    let dest = root.join(crate::backend::FL);
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    fs::write(&dest, b"").unwrap();
    assert_eq!(
        plan(&root, &Request::default()).unwrap_err(),
        tr!("download.empty_destination", dest.display())
    );
    assert_eq!(fs::metadata(&dest).unwrap().len(), 0);
    let part = root.join("test.part");
    fs::write(&part, b"abcd").unwrap();
    assert_eq!(resume_size(&part, 3).unwrap(), 0);
    assert!(!part.exists());
    fs::write(&part, b"ab").unwrap();
    assert_eq!(resume_size(&part, 3).unwrap(), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn single_weight_plan_uses_the_pinned_catalog() {
    let root =
        std::env::temp_dir().join(format!("metis-single-weight-plan-{}", std::process::id()));
    let items = plan_path(&root, crate::backend::FV).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path, crate::backend::FV);
    assert_eq!(items[0].bytes, 5_207_808_496);
    assert!(plan_path(&root, "not-in-catalog.safetensors").is_err());
}

#[test]
fn transfer_reports_progress_for_the_current_weight() {
    let root = std::env::temp_dir().join(format!("metis-download-progress-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let stage = root.join(".metis-downloads");
    fs::create_dir_all(&stage).unwrap();
    let e = Entry {
        path: "weights/sample-progress".into(),
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        url: String::new(),
    };
    fs::write(stage.join(format!("{}.part", e.sha256)), b"abc").unwrap();
    let updates = std::cell::RefCell::new(Vec::new());
    transfer(&root, std::slice::from_ref(&e), &AtomicU8::new(0), &|u| {
        if let Some(progress) = u.progress {
            updates.borrow_mut().push((u.text, progress));
        }
    })
    .unwrap();
    let updates = updates.into_inner();
    let (text, progress) = updates.last().unwrap();
    assert_eq!(
        *progress,
        Progress {
            path: e.path.clone(),
            downloaded: 3,
            total: 3,
        }
    );
    assert!(text.contains(&e.path));
    assert!(
        updates
            .iter()
            .all(|(_, p)| p.path == e.path && p.total == 3)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn mlx_model_manifest_is_pinned_and_plannable() {
    let models = mlx_models();
    assert_eq!(models.len(), 4);
    assert_eq!(models[0].mode, crate::model::Mode::RelayVSR);
    for model in &models {
        assert_eq!(model.files.len(), 4);
        for file in &model.files {
            assert!(file.path.starts_with(&format!("mlx/{}/", model.id)));
            assert!(file.bytes > 0);
            assert_eq!(file.sha256.len(), 64);
            assert!(file.url.contains("/resolve/"));
            assert!(file.url.ends_with(file.path.rsplit("/").next().unwrap()));
        }
    }
    let root = std::env::temp_dir().join(format!("metis-mlx-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let needs = plan_model(&root, &models[0]).unwrap();
    assert_eq!(needs.len(), 4);
    assert_eq!(needs[0].path, models[0].files[0].path);
}

#[test]
fn identifies_complete_mlx_download_batches() {
    let model = mlx_models().into_iter().next().unwrap();
    assert_eq!(mlx_model_for_entries(&model.files).unwrap().id, model.id);
    assert_eq!(
        mlx_model_for_entries(&model.files[..model.files.len() - 1])
            .unwrap()
            .id,
        model.id
    );
    assert!(mlx_model_for_entries(&[]).is_none());
}

#[test]
fn ltx_model_manifest_is_pinned_complete_and_plannable() {
    let models = ltx_models();
    assert_eq!(models.len(), 3);
    let packs: Vec<_> = models
        .iter()
        .filter(|m| m.kind == LtxModelKind::Pack)
        .collect();
    let encoders: Vec<_> = models
        .iter()
        .filter(|m| m.kind == LtxModelKind::TextEncoder)
        .collect();
    assert_eq!(packs.len(), 2);
    assert_eq!(encoders.len(), 1);
    for model in &models {
        assert!(!model.files.is_empty());
        for file in &model.files {
            assert!(file.path.starts_with(&format!("ltx/{}/", model.id)));
            assert!(file.bytes > 0);
            assert_eq!(file.sha256.len(), 64);
            assert!(file.url.starts_with("https://huggingface.co/"));
            assert!(file.url.contains("/resolve/"));
            assert!(file.url.ends_with(file.path.rsplit('/').next().unwrap()));
        }
        if model.kind == LtxModelKind::Pack {
            for required in crate::ltx::REQUIRED_WEIGHTS {
                assert!(
                    model
                        .files
                        .iter()
                        .any(|file| file.path == format!("ltx/{}/{required}", model.id)),
                    "{} missing {required}",
                    model.id
                );
            }
        }
    }
    let root = std::env::temp_dir().join(format!("metis-ltx-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let needs = plan_ltx_model(&root, &models[0]).unwrap();
    assert_eq!(needs.len(), models[0].files.len());
    assert_eq!(
        ltx_model_for_entries(&models[0].files).unwrap().id,
        models[0].id
    );
    assert!(ltx_model_for_entries(&[]).is_none());
}

#[test]
fn custom_ltx_pack_is_resolved_by_contents_not_q4_fallback() {
    let root = std::env::temp_dir().join(format!("metis-ltx-pack-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let models = root.join("models");
    fs::create_dir_all(&models).unwrap();

    let empty = root.join("fresh");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        resolve_ltx_pack(&models, &empty, false).unwrap().id,
        "ltx-2.3-mlx-q4"
    );
    assert_eq!(
        resolve_ltx_pack(&models, Path::new(""), false).unwrap().id,
        "ltx-2.3-mlx-q4"
    );
    let standard_q8 = models.join("ltx").join("ltx-2.3-mlx-q8");
    assert_eq!(
        resolve_ltx_pack(&models, &standard_q8, false).unwrap().id,
        "ltx-2.3-mlx-q8"
    );

    let custom_q8 = root.join("my-pack");
    fs::create_dir_all(&custom_q8).unwrap();
    File::create(custom_q8.join("transformer-dev.safetensors"))
        .unwrap()
        .set_len(20_597_189_549)
        .unwrap();
    assert_eq!(
        resolve_ltx_pack(&models, &custom_q8, false).unwrap().id,
        "ltx-2.3-mlx-q8"
    );

    let custom_q4 = root.join("q4-pack");
    fs::create_dir_all(&custom_q4).unwrap();
    File::create(custom_q4.join("transformer-dev.safetensors"))
        .unwrap()
        .set_len(11_322_002_285)
        .unwrap();
    assert_eq!(
        resolve_ltx_pack(&models, &custom_q4, false).unwrap().id,
        "ltx-2.3-mlx-q4"
    );

    let shared_only = root.join("shared");
    fs::create_dir_all(&shared_only).unwrap();
    File::create(shared_only.join("connector.safetensors"))
        .unwrap()
        .set_len(6_344_495_512)
        .unwrap();
    assert!(resolve_ltx_pack(&models, &shared_only, false).is_none());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn removing_model_entries_stays_inside_the_model_root() {
    let root = std::env::temp_dir().join(format!("metis-model-remove-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let models = root.join("models");
    fs::create_dir_all(models.join("ltx/pack")).unwrap();
    fs::write(models.join("file.bin"), b"x").unwrap();
    fs::write(models.join("ltx/pack/weight.bin"), b"x").unwrap();
    let outside = root.join("keep.txt");
    fs::write(&outside, b"x").unwrap();

    assert!(remove_model_entry(&models, "../keep.txt").is_err());
    assert!(remove_model_entry(&models, "/etc/passwd").is_err());
    remove_model_entry(&models, "file.bin").unwrap();
    assert!(!models.join("file.bin").exists());
    remove_model_entry(&models, "ltx/pack").unwrap();
    assert!(!models.join("ltx/pack").exists());
    remove_model_entry(&models, "missing.bin").unwrap();
    assert!(outside.exists());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn wan_and_hunyuan_manifests_are_pinned_complete_and_plannable() {
    let wan = wan_models();
    assert_eq!(wan.len(), 1);
    for file in &wan[0].files {
        assert!(file.path.starts_with("wan22/"));
        assert!(file.bytes > 0 && file.sha256.len() == 64);
        assert!(file.url.starts_with("https://huggingface.co/"));
        assert!(file.url.contains("/resolve/"));
    }
    for required in crate::wan::REQUIRED_WEIGHTS {
        assert!(
            wan[0]
                .files
                .iter()
                .any(|file| file.path == format!("wan22/{required}"))
        );
    }
    let hy = hunyuan_models();
    assert_eq!(hy.len(), 1);
    for file in &hy[0].files {
        assert!(file.path.starts_with("hunyuan/"));
        assert!(file.bytes > 0 && file.sha256.len() == 64);
        assert!(file.url.starts_with("https://huggingface.co/"));
        assert!(file.url.contains("/resolve/"));
    }
    for required in crate::hunyuan::REQUIRED_WEIGHTS {
        assert!(
            hy[0]
                .files
                .iter()
                .any(|file| file.path == format!("hunyuan/{required}"))
        );
    }
    let root = std::env::temp_dir().join(format!("metis-external-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    assert_eq!(
        plan_ltx_model(&root, &wan[0]).unwrap().len(),
        wan[0].files.len()
    );
    assert_eq!(
        plan_ltx_model(&root, &hy[0]).unwrap().len(),
        hy[0].files.len()
    );
}

#[test]
fn lora_manifest_is_pinned_and_plannable() {
    let models = lora_models();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].trigger, "r34l1sm");
    for model in &models {
        assert!(!model.files.is_empty());
        for file in &model.files {
            assert!(file.path.starts_with("loras/"));
            assert!(file.bytes > 0);
            assert_eq!(file.sha256.len(), 64);
            assert!(file.url.contains("/resolve/"));
            assert!(file.url.ends_with(file.path.rsplit('/').next().unwrap()));
        }
    }
    let root = std::env::temp_dir().join(format!("metis-lora-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let needs = plan_entries(&root, &models[0].files).unwrap();
    assert_eq!(needs.len(), 1);
    assert_eq!(needs[0].path, models[0].files[0].path);
}

#[test]
fn pause_keeps_partial_while_cancel_discards_it() {
    let root = std::env::temp_dir().join(format!("metis-download-pause-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let stage = root.join(".metis-downloads");
    fs::create_dir_all(&stage).unwrap();
    let entry = Entry {
        path: "weights/sample-pause".into(),
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        url: String::new(),
    };
    let part = stage.join(format!("{}.part", entry.sha256));
    fs::write(&part, b"ab").unwrap();
    let changes = Changes::default();
    let mut downloads = Downloads::new(changes);
    *crate::storage::lock(&downloads.view) = Snapshot {
        active: false,
        paused: true,
        text: tr!("download.paused").into(),
        progress: Some(Progress {
            path: entry.path.clone(),
            downloaded: 2,
            total: 3,
        }),
    };
    downloads.job = Some((root.clone(), vec![entry.clone()]));
    assert_eq!(downloads.stop.load(Ordering::Acquire), STOP_NONE);
    assert!(part.exists());
    downloads.cancel();
    assert!(!part.exists());
    assert!(!downloads.snapshot().paused);
    assert_eq!(downloads.snapshot().progress, None);
    assert!(downloads.resume().is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn mirror_url_rewrites_only_huggingface_origin() {
    assert_eq!(
        mirror_url("https://huggingface.co/org/repo/resolve/abc/file.safetensors"),
        "https://hf-mirror.com/org/repo/resolve/abc/file.safetensors"
    );
    assert_eq!(
        mirror_url("https://example.com/file"),
        "https://example.com/file"
    );
}
