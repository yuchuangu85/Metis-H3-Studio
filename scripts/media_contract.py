"""Decoded-media checks shared by the production and local render verifiers."""
from fractions import Fraction
import json
from pathlib import Path
import subprocess


def probe(path):
    return json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path
    ]))["streams"]


def image_output(req):
    return req.get("mode") == "Image" or (
        req.get("mode") in {"SeedVR2", "RelayVSR", "Repaint"} and
        Path(req["advanced"]["source"]).suffix.lower() in {".jpg", ".jpeg", ".png"}
    )


def verify_media(result, req):
    opts = req.get("advanced", {})
    upscale = req.get("mode") in {"SeedVR2", "RelayVSR"}
    still = image_output(req)
    scale = opts.get("scale", 2) if upscale or opts.get("post_upscale") else 1
    if (upscale or opts.get("post_upscale")) and scale not in (2, 4):
        raise ValueError("expected a 2x or 4x scale")
    if upscale:
        source = probe(opts["source"])
        original = next((s for s in source if s["codec_type"] == "video"), None)
        if original is None:
            raise ValueError("source has no visual stream")
        width, height = original["width"], original["height"]
        original_audio = next((s for s in source if s["codec_type"] == "audio"), None)
        expected_audio = original_audio is not None
        if original_audio is not None and "duration" in original_audio:
            audio_duration = float(original_audio["duration"])
        else:
            audio_duration = None
        if not still:
            frames = int(original["nb_read_frames"])
            fps = Fraction(original["avg_frame_rate"])
            duration = float(original["duration"])
    else:
        width, height = req["width"], req["height"]
        # Match ModelFamily::has_audio, including after chained upscaling.
        expected_audio = not still and req.get("family", "H3") not in {"Wan22", "HunyuanVideo15"}
        audio_duration = req["frames"] / 24 if expected_audio else None
        if not still:
            frames, fps, duration = req["frames"], 24, req["frames"] / 24

    streams = probe(result)
    video, = (s for s in streams if s["codec_type"] == "video")
    audio = [s for s in streams if s["codec_type"] == "audio"]
    if (video["width"], video["height"]) != (width * scale, height * scale):
        raise ValueError("decoded dimensions do not match the requested size and scale")
    if still:
        if video["codec_name"] != "png" or int(video["nb_read_frames"]) != 1:
            raise ValueError("expected one PNG image")
    elif (frames <= 0 or fps <= 0 or int(video["nb_read_frames"]) != frames
          or Fraction(video["avg_frame_rate"]) != fps
          or not abs(float(video["duration"]) - duration) <= 0.08):
        raise ValueError("decoded frame count, rate or duration does not match")
    if len(audio) != int(expected_audio):
        raise ValueError("unexpected audio stream count")
    if audio:
        if int(audio[0]["nb_read_frames"]) < 1:
            raise ValueError("empty audio")
        if audio_duration is not None and not abs(float(audio[0]["duration"]) - audio_duration) <= 0.125:
            raise ValueError("unexpected audio duration")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", result,
                    "-map", "0:v:0", "-map", "0:a:0?", "-f", "null", "-"], check=True)
    return streams
