#!/usr/bin/env python3
"""Exercise the actual Metal DiT, canvas VAE, RefMod and overlap path using pinned tiny checkpoints.
Offline; expects the five pinned mmh3 fixtures named below (video_encoder_tiny may be named golden)."""
import argparse
import array
import json
import math
import pathlib
import struct
import subprocess
import runpy
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("fixtures", type=pathlib.Path, nargs="?", default=root / ".build/validation")
parser.add_argument("--reuse-evidence", type=pathlib.Path, help="also benchmark short, joint and mixed pairs")
parser.add_argument("--rounds", type=int, default=2)
options = parser.parse_args()
if options.rounds < 1:
    parser.error("expected a positive round count")
fixtures = options.fixtures.resolve()
engine = root / ".build/metis-engine-target/release"
def fixture(name, digest):
    p = fixtures / name
    assert subprocess.check_output(["git", "hash-object", p], text=True).strip() == digest, p
    return p
def read(p):
    with open(p, "rb") as f:
        h = json.loads(f.read(struct.unpack("<Q", f.read(8))[0]))
        return h, f.read()
def write(p, ts):
    h, data = {}, bytearray()
    for name, info, value in ts:
        h[name] = dict(info, data_offsets=[len(data), len(data) + len(value)])
        data.extend(value)
    hdr = json.dumps(h).encode()
    hdr += b" " * (-len(hdr) % 8)
    p.write_bytes(struct.pack("<Q", len(hdr)) + hdr + data)
def tensors(p):
    h, data = read(p)
    return [(k, v, data[slice(*v["data_offsets"])]) for k, v in h.items() if k != "__metadata__"]
def values(p, name):
    item, = [x for x in tensors(p) if x[0] == name]
    assert item[1]["dtype"] == "F32"
    return item[1]["shape"], array.array("f", item[2])
def run(*args):
    subprocess.run(list(map(str, args)), check=True)

with tempfile.TemporaryDirectory(prefix="metis-metal-") as work:
    d = pathlib.Path(work)
    dit = fixture("dit_tiny.safetensors", "b38ad2aa161ae75ebef2510daf285b9ef18d42df")
    vae = fixture("golden.safetensors" if (fixtures / "golden.safetensors").exists() else "video_encoder_tiny.safetensors", "c5f3a2ad9c2a3d73ca1553760127dc06a8473046")
    weights = tensors(dit)
    write(d / "dit", [(k[7:], v, b) for k, v, b in weights if k.startswith("weight.")])
    write(d / "context", [("context", v, b) for k, v, b in weights if k == "input.context"])
    models = d / "models"
    (models / "vae").mkdir(parents=True)
    (models / "vae/minimax_h3_video_vae_fp16.safetensors").symlink_to(vae)
    common = [engine / "mmh3-tools", "latent", "--models", models, "--dit", d/"dit", "--context", d/"context",
              "--width", 64, "--height", 64, "--frames", 22, "--steps", 2]
    run(*common, "--seed", 2, "--metis-tail-out", d/"carry", "--metis-overlap", 5, "--out", d/"first")
    run(*common, "--seed", 3, "--metis-tail-in", d/"carry", "--metis-overlap", 5, "--out", d/"second")
    for key, lanes in [("video", 24), ("audio", 64)]:
        _, c = values(d/"carry", key)
        _, z = values(d/"second", key)
        _, prev = values(d/"first", key)
        n, stride = len(c)//lanes, len(z)//lanes
        assert all(math.isfinite(v) for v in z)
        for lane in range(lanes):
            prefix = z[lane*stride:lane*stride+n]
            tail = prev[(lane+1)*stride-n:(lane+1)*stride]
            saved = c[lane*n:(lane+1)*n]
            assert saved == tail
            assert max(abs(x-y) for x,y in zip(prefix, saved)) < 1.e-5

    run("ffmpeg","-v","error","-f","lavfi","-i","testsrc2=size=64x64:rate=24","-frames:v",22,"-c:v","h264_videotoolbox",d/"clip.mp4")
    run("ffmpeg","-v","error","-i",d/"clip.mp4","-frames:v",1,d/"ref.png")
    run(engine/"mmh3","metis-refmod","--models",models,"--reference",d/"clip.mp4","--reference",d/"ref.png","--out",d/"bundle")
    run(engine/"mmh3","metis-refmod","inspect",d/"bundle")
    h, _ = read(d/"bundle")
    meta = json.loads(h["__metadata__"]["refmod_meta"])
    assert [m["kind"] for m in meta["members"]] == ["video", "image"]
    _, expected = values(d/"bundle", "ref_0")
    for maskname,mask in [("black",bytes(64*64)),("white",bytes([255])*4096),("moving",b"".join(bytes([int(i*255/21)])*4096 for i in range(22)))]:
        (d/"mask").write_bytes(mask)
        run(*common, "--seed",2,"--metis-canvas",d/"clip.mp4","--metis-mask",d/"mask","--out",d/maskname)
        _, z = values(d/maskname, "video")
        assert all(math.isfinite(v) for v in z)
        if maskname=="black":
            # RefMod video import rounds decoded RGB to bytes; canvas input stays float.
            err=max(abs(x-y) for x,y in zip(z,expected));print("max vs byte-rounded RefMod:",err,flush=True)
            run(*common,"--seed",7,"--metis-canvas",d/"clip.mp4","--metis-mask",d/"mask","--out",d/"black2")
            assert max(abs(x-y) for x,y in zip(z,values(d/"black2","video")[1])) < 1.e-5
            assert err < .015
        if maskname=="white":
            assert max(abs(x-y) for x,y in zip(z,values(d/"first","video")[1])) < 1.e-4
    # Joint averaging uses one global state; two and three partially overlapping windows.
    for frames in [39,56]:
        args=common.copy()
        args[args.index("--frames")+1]=frames
        for suffix in ["a","b"]:
            run(*args,"--seed",4,"--metis-joint-window",22,"--metis-overlap",5,"--out",d/suffix)
        for key in ["video","audio"]:
            shape,z=values(d/"a",key)
            assert shape == ([24,(frames-5)//17*5+2,4,4] if key=="video" else [32,2,round(frames*40/24)])
            assert all(map(math.isfinite,z)) and z==values(d/"b",key)[1]
    (d/"mask").write_bytes(bytes([255])*4096)
    run(*common,"--seed",2,"--metis-canvas",d/"clip.mp4","--metis-mask",d/"mask","--metis-denoise",0.5,"--out",d/"weaker")
    assert values(d/"weaker","video")[1]!=values(d/"white","video")[1]
    # Frozen RefMod and Viggle tests use precomputed context instead of a production text model.
    for pct in [40,100]:
        run(*common,"--seed",2,"--metis-refmod",d/"bundle","--metis-refmod-percent",pct,"--out",d/str(pct))
    assert values(d/"40","video")[1]!=values(d/"100","video")[1]
    # Widen only the tiny audio test head from 4 to 32 channels to match H3 DiT input.
    # This synthetic fixture checks real routing/shape and pins, not speech, identity or model quality.
    tiny=fixture("audio_encoder_tiny.safetensors","beb9b9f6bc692227c6f6d12d00a99bac8dfac004")
    params=[]
    for k,v,b in tensors(tiny):
        if not k.startswith("weight."): continue
        k=k[7:];shape=v["shape"]
        if k.startswith(("mean_proj.","pre_block.","latents_")) and any(n in (4,8) for n in shape):
            v=dict(v,shape=[n*8 if n in (4,8) else n for n in shape])
        # Stable synthetic weights: neutral norm/scale, small affine biases, zero kernels.
        assert v["dtype"]=="F32"
        unit=k=="latents_std" or "alpha" in k or ("norm" in k and k.endswith("weight"))
        val=1.0 if unit else (0.025 if k.endswith(".bias") else 0.0)
        params.append((k,v,(array.array("f",[val])*math.prod(v["shape"])).tobytes()))
    write(models/"vae/minimax_h3_audio_vae_fp32.safetensors",params)
    run("ffmpeg","-v","error","-f","lavfi","-i","sine=frequency=433:duration=0.9","-ar",32000,"-ac",2,d/"tone.wav")
    run(engine/"mmh3","metis-refmod","--models",models,"--reference",d/"tone.wav","--retention",0.7,"--out",d/"voice")
    run(engine/"mmh3","metis-refmod","inspect",d/"voice")
    run(*common,"--seed",2,"--metis-refmod",d/"bundle","--metis-refmod-percent",40,"--metis-refmod",d/"voice","--metis-refmod-percent",70,"--out",d/"stack")
    assert all(map(math.isfinite,values(d/"stack","audio")[1]))
    swap=d/"viggle_remake_swap_pruned_int8_convrot.safetensors"
    swap.symlink_to(d/"dit")
    args=common.copy();args[args.index("--steps")+1]=6;args[args.index("--dit")+1]=swap
    args.extend(["--schedule","metis-viggle-swap","--reference-video",d/"clip.mp4","--reference",d/"ref.png","--seed",4])
    for label,extra in [("nopin",[]),("pin0",["--metis-pins",0,"--metis-keyframe-until",0]),("pin9",["--metis-pins",0,"--metis-keyframe-until",0.9])]:
        run(*args,*extra,"--out",d/label)
        assert all(map(math.isfinite,values(d/label,"video")[1]))
    assert values(d/"pin0","video")[1]!=values(d/"pin9","video")[1]
    assert values(d/"pin9","video")[1]!=values(d/"nopin","video")[1]
    assert values(d/"pin0","audio")[1]==values(d/"nopin","audio")[1]
    # A source with an AAC track must take the same late decode / audio VAE path as
    # a silent guide, not fail or silently omit the guide. The synthetic encoder
    # has zero kernels; do not use these test weights to judge audio fidelity.
    run("ffmpeg","-v","error","-i",d/"clip.mp4","-i",d/"tone.wav","-map","0:v","-map","1:a","-c:v","copy","-c:a","aac",d/"voiced.mp4")
    voiced_args=list(args); voiced_args[voiced_args.index("--reference-video")+1]=d/"voiced.mp4"
    run(*voiced_args,"--out",d/"voiced")
    assert all(map(math.isfinite,values(d/"voiced","audio")[1]))
    edit=d/"viggle_remake_edit_pruned_int8_convrot.safetensors";edit.symlink_to(d/"dit")
    editargs=list(args);editargs[editargs.index("--dit")+1]=edit;editargs[editargs.index("--schedule")+1]="metis-viggle-edit"
    run(*editargs,"--out",d/"edited")
    assert values(d/"edited","video")[1]!=values(d/"nopin","video")[1]
    # Real decoders and VideoToolbox mux on the same 64px fixture. No render substitutes.
    vdec=fixture("vae_tiny.safetensors","13fa5a69d4d050a31ee604f5dad5475e8c56aa7d")
    adec=fixture("audio_vae_tiny.safetensors","1909417547c81eecef654e623117b6eb007413a0")
    def merged(path, original, decoder):
        entries={k:(k,v,b) for k,v,b in tensors(original) if not k.startswith(("input.","output.","intermediate."))}
        for k,v,b in tensors(decoder):
            if k.startswith("weight."):
                name=k[7:]
                entries.setdefault(name,(name,v,b))
        if path.is_symlink(): path.unlink()
        write(path,list(entries.values()))
    merged(models/"vae/minimax_h3_video_vae_fp16.safetensors",vae,vdec)
    merged(models/"vae/minimax_h3_audio_vae_fp32.safetensors",models/"vae/minimax_h3_audio_vae_fp32.safetensors",adec)
    # Same local sampler and carry through a single persistent engine process.
    session_args = [
        [*common[2:], "--seed", 2, "--metis-overlap", 5, "--metis-tail-out", d/"session-carry", "--out", d/"session-first.mp4"],
        [*common[2:], "--seed", 3, "--metis-overlap", 5, "--metis-tail-in", d/"session-carry", "--out", d/"session-second.mp4"],
    ]
    def packet(args):
        encoded = [str(arg).encode() for arg in args]
        return struct.pack("<I", len(encoded)) + b"".join(struct.pack("<I", len(arg)) + arg for arg in encoded)
    log = subprocess.check_output([engine/"mmh3", "metis-local-session-v1"], input=b"".join(map(packet, session_args)))
    assert log.startswith(b"METIS_LOCAL_SESSION_V1\n") and log.count(b"METIS_LOCAL_OK_V1\n") == 2
    assert (d/"session-carry").read_bytes() == (d/"carry").read_bytes()
    for name in ["session-first.mp4", "session-second.mp4"]:
        run("ffmpeg", "-v", "error", "-xerror", "-i", d/name, "-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-")
    # A joint plan changes evaluation windows only. Both shapes must share the same DiT.
    joint_args = [*common[2:], "--seed", 3, "--metis-joint-window", 22,
                  "--metis-overlap", 5, "--out", d/"session-joint.mp4"]
    joint_args[joint_args.index("--frames") + 1] = 39
    short_args = [*common[2:], "--seed", 2, "--out", d/"session-short.mp4"]
    mixed = subprocess.check_output([engine/"mmh3", "metis-local-session-v1"],
                                    input=packet(short_args) + packet(joint_args))
    assert mixed.count(b"METIS_LOCAL_OK_V1\n") == 2
    # Low-memory devices may deliberately decline to keep the loaded model.
    if b"Metis local session: reused DiT" in log:
        assert b"Metis local session: reused DiT" in mixed, mixed.decode()
    if options.reuse_evidence:
        benchmark = runpy.run_path(str(root / "scripts/benchmark-model-reuse.py"))
        benchmark["tiny_benchmark"](engine / "mmh3", short_args, joint_args, packet,
                                    options.reuse_evidence, options.rounds)
    failed = subprocess.run([engine/"mmh3", "metis-local-session-v1"], input=packet(["--frames", "invalid"]), capture_output=True)
    assert failed.returncode != 0 and b"METIS_LOCAL_ERROR_V1 " in failed.stdout
    print("PASS · local Metal session spans two carry windows and reports request errors")
    joint=common.copy();joint[joint.index("--frames")+1]=39
    for label,cmd,extra,frames in [
        ("joint-clip",joint,["--metis-joint-window",22,"--metis-overlap",5],39),
        ("viggle-clip",args,["--metis-pins",0,"--metis-keyframe-until",0.85],22),
        ("edited-clip",editargs,[],22),
        ("refmod-clip",common,["--metis-refmod",d/"bundle","--metis-refmod-percent",70],22),
        ("mask-clip",common,["--metis-canvas",d/"clip.mp4","--metis-mask",d/"mask","--metis-denoise",0.85],22)]:
        mp4=d/(label+".mp4")
        run(engine/"mmh3","generate",*cmd[2:],*extra,"--out",mp4)
        tracks=json.loads(subprocess.check_output(["ffprobe","-v","error","-show_streams","-of","json",mp4]))["streams"]
        vid,=[t for t in tracks if t["codec_type"]=="video"]
        assert (vid["width"],vid["height"],int(vid["nb_frames"]))==(64,64,frames) and any(t["codec_type"]=="audio" for t in tracks)
        run("ffmpeg","-v","error","-xerror","-i",mp4,"-f","null","-")
    print("PASS · five decoded synthetic-weight H.264/audio MP4s: joint window, Viggle, RefMod and inpaint")
    print("PASS · joint window, weighted RefMods, denoise strength, Viggle recipe and pin release on synthetic Metal fixtures")
    print("PASS · Metal DiT: video/audio carry, black/white and dynamic mask; Metal VAE: mixed v5 bundle")
