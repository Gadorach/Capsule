"""Make optional, private Vita movie files from a player's original recordings."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def prepare(source, target, pictures):
    if target.exists():
        raise FileExistsError(target)
    # The original program stream contains duplicate timestamps. Keep every
    # picture in presentation order, including repeated animation exposures.
    # MPEG-1 doesn't flag the woven fields, so process every frame.
    video = ("settb=1001/30000,setpts=N,"
             "bwdif=mode=send_frame:parity=tff:deint=all,"
             "setfield=prog,setsar=1,format=yuv420p")
    duration = pictures * 1001 / 30000
    audio = f"asetpts=N/SR/TB,aresample=48000,apad,atrim=end={duration:.8f}"
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        part = Path(temp) / target.name
        subprocess.run([
            "ffmpeg", "-nostdin", "-v", "error", "-i", str(source),
            "-map", "0:v:0", "-map", "0:a:0", "-vf", video, "-af", audio,
            "-c:v", "libx264", "-threads", "4", "-profile:v", "baseline",
            "-level", "3.0", "-preset", "medium", "-crf", "16",
            "-maxrate", "4500k", "-bufsize", "5000k", "-g", "30",
            "-r", "30000/1001", "-c:a", "aac", "-ac", "2", "-b:a", "192k",
            "-movflags", "+faststart", str(part),
        ], check=True)
        probe = subprocess.check_output([
            "ffprobe", "-v", "error", "-show_streams", "-of", "json", str(part)
        ])
        v, a = json.loads(probe)["streams"]
        if (v["codec_name"] != "h264" or v["width"] != 640 or v["height"] != 448
                or v["r_frame_rate"] != "30000/1001" or int(v["nb_frames"]) != pictures
                or v.get("field_order", "progressive") != "progressive" or a["codec_name"] != "aac"
                or a["channels"] != 2 or a["sample_rate"] != "48000"
                or abs(float(a["duration"]) - duration) > .05):
            raise ValueError(f"Unexpected movie format or duration: {v}, {a}")
        flags = subprocess.check_output([
            "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_frames",
            "-show_entries", "frame=interlaced_frame", "-of", "json", str(part)
        ])
        if [f["interlaced_frame"] for f in json.loads(flags)["frames"]] != [0] * pictures:
            raise ValueError("Expected progressive video with one picture per original frame")
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i",
                        str(part), "-f", "null", "-"], check=True)
        part.rename(target)
        print(f"{target}: {pictures} frames, {duration:.3f} seconds")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Directory with opening.sfd and ending.sfd")
    parser.add_argument("output", type=Path, help="Private output directory for this edition")
    args = parser.parse_args()
    for film, count in [("opening", 2473), ("ending", 1400)]:
        prepare(args.source / f"{film}.sfd", args.output / f"{film}.mp4", count)
