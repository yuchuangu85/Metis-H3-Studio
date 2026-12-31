//! End-to-end local media tests. Only model inference is substituted.
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(c: &mut Command) {
    let r = c.output().unwrap();
    assert!(
        r.status.success(),
        "{:?}: {}",
        c,
        String::from_utf8_lossy(&r.stderr)
    )
}
fn write_exe(p: &Path, body: &str) {
    fs::write(p, body).unwrap();
    fs::set_permissions(p, fs::Permissions::from_mode(0o700)).unwrap()
}
fn launch(spec: Value, dir: &Path, ok: bool) -> PathBuf {
    fs::create_dir(dir).unwrap();
    let p = dir.join("spec.json");
    let image = spec[1]["mode"]
        .as_str()
        .is_some_and(|m| matches!(m, "SeedVR2" | "RelayVSR"))
        && spec[1]["advanced"]["source"]
            .as_str()
            .is_some_and(|s| s.ends_with(".png"));
    let out = dir.join(if image { "result.png" } else { "result.mp4" });
    fs::write(&p, serde_json::to_vec(&spec).unwrap()).unwrap();
    let r = Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"))
        .arg("--local-workflow")
        .arg(p)
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(
        r.status.success(),
        ok,
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
    out
}
#[test]
#[ignore = "requires installed FFmpeg and macOS VideoToolbox"]
fn local_media_contracts() {
    let root = Scratch(std::env::temp_dir().join(format!(
            "metis contracts {}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    fs::create_dir(&root.0).unwrap();
    let d = &root.0;
    let f = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .unwrap();
    let source = d.join("source.mp4");
    let mask = d.join("gray mask.png");
    run(Command::new(f)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=128x128:r=24:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=330:duration=1",
            "-c:v",
            "h264_videotoolbox",
            "-c:a",
            "aac",
        ])
        .arg(&source));
    run(Command::new(f)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=128x128,drawbox=x=64:y=0:w=64:h=128:color=white:t=fill",
            "-frames:v",
            "1",
        ])
        .arg(&mask));
    let engine = d.join("fixture engine");
    let script = format!(
        r#"#!/bin/bash
set -eu
if [[ $# -eq 0 ]]; then echo '[--lora-strength X] [--metis-loras JSON] [--metis-window-prompts JSON]'; exit 0; fi
shift
out=; n=; ref=; pic=; first=; prompt=; dit=; mask=; canvas=; tail_in=; tail_out=; schedule=; steps=; w=128; h=128; joint=; overlap=; window_prompts=
while [[ $# -gt 0 ]]; do case "$1" in
--width) w=$2;; --height) h=$2;; --out) out=$2;; --frames) n=$2;; --reference-video) ref=$2;; --first-frame) first=$2;;
--metis-joint-window) joint=$2;; --metis-window-prompts) window_prompts=$2;; --metis-overlap) overlap=$2;; --metis-mask) mask=$2;; --metis-canvas) canvas=$2;; --metis-tail-in) tail_in=$2;; --metis-tail-out) tail_out=$2;; --schedule) schedule=$2;; --steps) steps=$2;;
--reference) pic=$2;; --prompt) prompt=$2;; --dit) dit=$2;;
esac; shift 2; done
case "$prompt" in
timeline-red) [[ "$out" == */shot-0/grid.mp4 && -z "$joint" && "$n" == 158 && "$dit" == *fl2va* && "$steps" == 20 ]] || exit 82;;
timeline-long) [[ "$out" == */shot-0/joint.mp4 && "$joint" == 124 && "$overlap" == 39 && "$dit" == *fl2va* && "$steps" == 20 ]] || exit 83;;
timeline-blue) [[ "$out" == */shot-1/grid.mp4 && -z "$tail_in" && -z "$tail_out" && "$n" == 56 ]];;
timeline-group) [[ "$out" == */grid.mp4 && "$n" == 39 ]];;
textvideo) [[ -z "$ref" && -z "$pic" && "$dit" == *fl2va* && "$steps" == 20 ]];;
edit) [[ -s "$ref" && -s "$pic" && "$dit" == *viggle_remake_edit* && "$schedule" == metis-viggle-edit && "$steps" == 6 ]];;
replace) [[ -s "$ref" && -s "$pic" && "$dit" == *ref2va* ]];;
viggle) [[ -s "$ref" && -s "$pic" && "$dit" == *viggle_remake_swap* && "$schedule" == metis-viggle-swap && "$steps" == 6 ]];;
refpaint) [[ -s "$canvas" && -s "$mask" && -s "$pic" && "$dit" == *ref2va* ]];;
repaint) [[ -s "$canvas" && -s "$mask" && -z "$ref" && "$dit" == *fl2va* ]];;
joint) [[ -z "$tail_in" && -z "$tail_out" && "$joint" == 22 && "$overlap" == 5 ]];;
"beat1 || beat2 || beat3") [[ -z "$tail_in" && -z "$tail_out" && "$joint" == 22 && "$overlap" == 5 && "$window_prompts" == *'"beat1"'* ]];;
beat1) [[ "$out" == */part-0.mp4 && -z "$tail_in" && -n "$tail_out" ]];;
beat2|beat3) [[ "$out" != */part-0.mp4 && -s "$tail_in" && -z "$first" ]];;
*) exit 81;;
esac
if [[ -n "$tail_out" ]]; then echo fixture > "$tail_out"; fi
color=blue; if [[ "$prompt" == timeline-red || ( "$prompt" != timeline-group && $out == */part-0.mp4 ) ]]; then color=red; fi
duration=$(awk -v n="$n" 'BEGIN {{printf "%.9f",n/24}}')
exec '{f}' -v error -f lavfi -i "color=$color:s=${{w}}x${{h}}:r=24" -f lavfi -i sine=frequency=880 -t "$duration" -c:v h264_videotoolbox -c:a aac "$out"
"#
    );
    write_exe(&engine, &script);
    for e in serde_json::from_str::<Vec<Value>>(include_str!("../assets/checkpoints.json")).unwrap()
    {
        let p = d.join(e["path"].as_str().unwrap());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "fixture only").unwrap();
    }
    let settings = json!({"engine":engine,"models":d,"outputs":d});
    let mut req = json!({"mode":"Repaint","advanced":{"source":source,"mask":mask},"prompt":"repaint","width":128,"height":128,"frames":22,"steps":4,"seed":1,"first":null,"last":null,"references":[],"lora":null,"fast":false});
    let output = launch(json!([settings, req]), &d.join("repaint"), true);
    let pixels = Command::new(f)
        .args(["-v", "error", "-i"])
        .arg(output)
        .args([
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .output()
        .unwrap();
    assert!(pixels.status.success());
    let sample = |x: usize| &pixels.stdout[(64 * 128 + x) * 3..(64 * 128 + x) * 3 + 3];
    assert!(
        sample(20)[0] > 200 && sample(20)[2] < 55,
        "left={:?}",
        sample(20)
    );
    assert!(
        sample(100)[2] > 200 && sample(100)[0] < 55,
        "right={:?}",
        sample(100)
    );
    let mut cropped = req.clone();
    cropped["advanced"]["facefix"] = json!(true);
    launch(json!([settings, cropped]), &d.join("facefix"), true);
    let mut no_mask = req.clone();
    no_mask["advanced"]["mask"] = Value::Null;
    no_mask["advanced"]["denoise"] = json!(75);
    launch(json!([settings, no_mask]), &d.join("canvas-only"), true);
    no_mask["references"] = json!([mask]);
    no_mask["prompt"] = json!("refpaint");
    launch(json!([settings, no_mask]), &d.join("reference-paint"), true);
    req["frames"] = json!(39);
    launch(json!([settings, req]), &d.join("short"), false);
    req["frames"] = json!(22);
    req["mode"] = json!("Replace");
    req["references"] = json!([mask]);
    req["prompt"] = json!("replace");
    launch(json!([settings, req]), &d.join("replace"), true);
    req["mode"] = json!("ViggleSwap");
    req["steps"] = json!(6);
    req["prompt"] = json!("viggle");
    launch(json!([settings, req]), &d.join("viggle"), true);
    let mut edit = req.clone();
    edit["advanced"]["viggle_edit"] = json!(true);
    edit["prompt"] = json!("edit");
    launch(json!([settings, edit]), &d.join("edit"), true);
    let mut text = req.clone();
    text["mode"] = json!("TextVideo");
    text["references"] = json!([]);
    text["advanced"] = json!({});
    text["prompt"] = json!("textvideo");
    text["steps"] = json!(20);
    launch(json!([settings, text]), &d.join("h3"), true);
    // Both shots fit a single H3 pass. Defer cropping until assembly and
    // verify the cut on the delivery grid, not the padded engine grid.
    let mut timeline = text.clone();
    timeline["advanced"] = json!({"duration_seconds":8});
    timeline["width"] = json!(854);
    timeline["height"] = json!(480);
    timeline["frames"] = json!(192);
    timeline["prompt"] = json!(
        "### Shot 1 [0–6s | Exterior]\ntimeline-red\n### Shot 2 [6–8s | Interior]\ntimeline-blue"
    );
    let timed = launch(
        json!([settings, timeline]),
        &d.join("script-timeline"),
        true,
    );
    let color = |frame: u32| {
        let output = Command::new(f)
            .args(["-v", "error", "-i"])
            .arg(&timed)
            .args([
                "-vf",
                &format!("select=eq(n\\,{frame}),scale=1:1,format=rgb24"),
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 3);
        output.stdout
    };
    for frame in [0, 118, 119, 143] {
        let rgb = color(frame);
        assert!(rgb[0] > 200 && rgb[2] < 50, "{frame}: {rgb:?}");
    }
    for frame in [144, 191] {
        let rgb = color(frame);
        assert!(rgb[2] > 200 && rgb[0] < 50, "{frame}: {rgb:?}");
    }
    // Bracketed leading ranges must split into shots instead of one replayed prompt.
    let mut bracketed = timeline.clone();
    bracketed["prompt"] = json!("Title line\n\n(0-6秒)timeline-red\n\n（6–8秒）timeline-blue");
    let bracketed = launch(
        json!([settings, bracketed]),
        &d.join("script-bracketed"),
        true,
    );
    let bracketed_color = |frame: u32| {
        let output = Command::new(f)
            .args(["-v", "error", "-i"])
            .arg(&bracketed)
            .args([
                "-vf",
                &format!("select=eq(n\\,{frame}),scale=1:1,format=rgb24"),
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        output.stdout
    };
    for frame in [0, 143] {
        let rgb = bracketed_color(frame);
        assert!(rgb[0] > 200 && rgb[2] < 50, "bracketed {frame}: {rgb:?}");
    }
    for frame in [144, 191] {
        let rgb = bracketed_color(frame);
        assert!(rgb[2] > 200 && rgb[0] < 50, "bracketed {frame}: {rgb:?}");
    }
    let parts = timed.parent().unwrap().join("parts");
    assert!(parts.join("shot-0/grid.mp4").is_file());
    assert!(!parts.join("shot-0/result.mp4").exists());
    assert!(parts.join("shot-1/grid.mp4").is_file());
    assert!(!parts.join("shot-1/result.mp4").exists());

    // Beyond the 15 s single-pass limit the first shot must still use
    // overlapping context windows and finish delivery before assembly.
    let mut joint = timeline.clone();
    joint["advanced"]["duration_seconds"] = json!(18);
    joint["frames"] = json!(432);
    joint["prompt"] = json!("0–16s: timeline-long\n16–18s: timeline-blue");
    let long = launch(json!([settings, joint]), &d.join("script-joint"), true);
    let parts = long.parent().unwrap().join("parts");
    assert!(parts.join("shot-0/joint.mp4").is_file());
    assert!(parts.join("shot-0/result.mp4").is_file());
    assert!(parts.join("shot-1/grid.mp4").is_file());
    assert!(!parts.join("shot-1/result.mp4").exists());
    run(Command::new(f)
        .args(["-v", "error", "-xerror", "-i"])
        .arg(&timed)
        .args(["-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"]));
    timeline["prompt"] = json!("0–6s: timeline-red\n6–9s: timeline-blue");
    let bad_dir = d.join("script-wrong-duration");
    let missing = launch(json!([settings, timeline]), &bad_dir, false);
    assert!(!missing.exists() && !bad_dir.join("parts").exists());

    timeline["advanced"] = json!({"duration_seconds":9});
    timeline["frames"] = json!(216);
    timeline["prompt"] = json!(
        (0..9)
            .map(|n| format!("{n}–{}s: timeline-group", n + 1))
            .collect::<Vec<_>>()
            .join("\n")
    );
    launch(
        json!([settings, timeline]),
        &d.join("script-multi-batch"),
        true,
    );
    // Exercise exact A/V delivery (including multi-batch overlap, the portrait
    // and 4K canvas mismatch, and a non-preset integer duration) with a fake DiT only.
    for (sec, width, height) in [
        (5, 854, 480),
        (5, 480, 854),
        (5, 1280, 720),
        (5, 1920, 1080),
        (5, 3840, 2160),
        (46, 854, 480),
        (300, 854, 480),
    ] {
        let mut request = text.clone();
        request["advanced"] = json!({"duration_seconds":sec});
        request["width"] = json!(width);
        request["height"] = json!(height);
        request["frames"] = json!(sec * 24);
        let path = launch(
            json!([settings, request]),
            &d.join(format!("timed-{height}-{sec}")),
            true,
        );
        let probe = Command::new(Path::new(f).with_file_name("ffprobe"))
            .args([
                "-v",
                "error",
                "-count_frames",
                "-show_entries",
                "stream=codec_type,width,height,nb_read_frames,avg_frame_rate,duration",
                "-of",
                "json",
            ])
            .arg(&path)
            .output()
            .unwrap();
        assert!(probe.status.success());
        let streams: Value = serde_json::from_slice(&probe.stdout).unwrap();
        let streams = streams["streams"].as_array().unwrap();
        let video = streams.iter().find(|v| v["codec_type"] == "video").unwrap();
        let audio = streams.iter().find(|v| v["codec_type"] == "audio").unwrap();
        assert_eq!(video["width"], width);
        assert_eq!(video["height"], height);
        assert_eq!(video["nb_read_frames"], (sec * 24).to_string());
        assert_eq!(video["avg_frame_rate"], "24/1");
        assert!(
            (audio["duration"].as_str().unwrap().parse::<f64>().unwrap() - f64::from(sec)).abs()
                < 0.04
        );
    }
    req["steps"] = json!(5);
    launch(json!([settings, req]), &d.join("wrong-viggle"), false);
    req["references"] = json!([]);
    req["mode"] = json!("LongClip");
    req["prompt"] = json!("beat1 || beat2");
    req["frames"] = json!(56);
    req["advanced"] = json!({"window":22,"overlap":5});
    launch(
        json!([settings, req]),
        &d.join("long-missing-segment"),
        false,
    );
    req["prompt"] = json!("beat1 || beat2 || beat3");
    launch(json!([settings, req]), &d.join("long"), true);
    req["advanced"]["joint_window"] = json!(true);
    launch(json!([settings, req]), &d.join("joint-beats"), true);
    req["prompt"] = json!("joint");
    launch(json!([settings, req]), &d.join("joint"), true);
    for (mode, name) in [
        ("RelayVSR", "relayvsr-smoke"),
        ("SeedVR2", "seedvr2-package-smoke"),
    ] {
        let helper = d.join(name);
        fs::write(helper.with_extension("metis"), "metis-mlx-2").unwrap();
        write_exe(
            &helper,
            &format!(
                r#"#!/bin/bash
set -eu
if [[ "$1" == image ]]; then [[ -s "$4/config.json" && "$5" == --scale && "$6" == 2 && "${{11}}" == --detail ]]; exec '{f}' -v error -i "$2" -vf scale=iw*2:ih*2 -frames:v 1 "$3"; fi
if [[ "$3" == --image ]]; then [[ "$1" == --snapshot && "$5" == --out && "${{11}}" == --temporal-window && "${{17}}" == --seed ]]; exec '{f}' -v error -i "$4" -vf scale=iw*2:ih*2 -frames:v 1 "$6"; fi
if [[ "$1" == engine ]]; then [[ "$5" == --scale && "$6" == 2 && "$7" == --window && "$8" == 8 && "$9" == --seed && "${{10}}" == 1 && -s "$4/config.json" ]]; src="$2"; out="$3"
else [[ "$1" == --snapshot && -s "$2/config.json" && "$3" == --video && "$5" == --out && "$7" == --quant && "$8" == int8 && "$9" == --scale && "${{10}}" == 2 ]]; src="$4"; out="$6"; fi
exec '{f}' -v error -i "$src" -vf scale=iw*2:ih*2 -an -c:v h264_videotoolbox "$out"
"#
            ),
        );
        for w in [
            "generator_bf16",
            "decoder_fp32",
            "prompt_bf16",
            "transformer",
            "pos_emb",
            "vae",
        ] {
            fs::write(d.join(format!("{w}.safetensors")), "fixture only").unwrap();
        }
        fs::write(
            d.join("config.json"),
            r#"{"variant":"seedvr2-3b","quantization":{"bits":8,"group_size":64}}"#,
        )
        .unwrap();
        req["mode"] = json!(mode);
        req["advanced"] =
            json!({"source":source,"helper":helper,"weights":d,"scale":2,"relay_interval":7});
        launch(
            json!([{"outputs":d,"engine":"","models":""},req]),
            &d.join(mode),
            true,
        );
        let mut chained = req.clone();
        chained["mode"] = json!("Replace");
        chained["prompt"] = json!("replace");
        chained["frames"] = json!(22);
        chained["references"] = json!([mask]);
        chained["advanced"]["post_upscale"] = json!(mode);
        launch(
            json!([settings, chained]),
            &d.join(format!("post-{mode}")),
            true,
        );
        req["advanced"]["source"] = json!(mask);
        let png = launch(
            json!([{"outputs":d,"engine":"","models":""},req]),
            &d.join(format!("picture-{mode}")),
            true,
        );
        assert!(fs::read(png).unwrap().starts_with(b"\x89PNG"));
        req["advanced"]["scale"] = json!(3);
        launch(
            json!([settings, req]),
            &d.join(format!("invalid-{mode}")),
            false,
        );
    }
}
