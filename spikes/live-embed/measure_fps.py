"""Does running Godot inside Levelsmith cost frames? Same place, same size, vsync off: Godot alone, then inside the host.

    python -X utf8 -B spikes/live-embed/measure_fps.py --godot <exe> --project <dir> --scene <res://...> --out <dir>

Run it on the game project's private desktop (experiences/outillage/godot-bureau). Conditions alternate (alone, embedded,
alone, embedded) to spread the noise of other GPU work. Godot prints its frame rate every second (--print-fps); the
first 15 seconds (loading, shader compilation) are dropped. Writes fps.json to --out.
"""
import argparse
import json
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
FPS = re.compile(r"Project FPS: (\d+)")


def run(cmd, log, seconds, kill_after):
    t0 = time.monotonic()
    with open(log, "w", encoding="utf-8") as f:
        p = subprocess.Popen(cmd, stdout=f, stderr=subprocess.STDOUT)
        try:
            p.wait(timeout=kill_after)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
    samples = [int(m.group(1)) for m in FPS.finditer(Path(log).read_text("utf-8", "replace"))]
    return samples, round(time.monotonic() - t0, 1)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--godot", required=True)
    a.add_argument("--project", required=True)
    a.add_argument("--scene", required=True)
    a.add_argument("--out", required=True)
    a.add_argument("--size", default="1452x869")
    a.add_argument("--seconds", type=int, default=45)
    a.add_argument("--rounds", type=int, default=2)
    args = a.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    common = ["--audio-driver", "Dummy", "--print-fps", "--disable-vsync"]
    result = {"size": args.size, "seconds": args.seconds, "runs": []}
    for k in range(args.rounds):
        alone = [args.godot, "--path", args.project, "--resolution", args.size, "--position", "40,40", *common,
                 "--quit-after", str(args.seconds * 400), args.scene]
        embedded = [sys.executable, "-X", "utf8", "-B", str(HERE / "host.py"), "--godot", args.godot,
                    "--project", args.project, "--scene", args.scene, "--out", str(out / f"host-{k}"),
                    "--interactive", "--limit", str(args.seconds), "--viewport", args.size,
                    *[f"--godot-arg={x}" for x in common[2:]]]
        for name, cmd, log in (("alone", alone, out / f"alone-{k}.log"),
                               ("embedded", embedded, out / f"host-{k}" / "godot.log")):
            log.parent.mkdir(parents=True, exist_ok=True)
            if name == "alone":
                samples, took = run(cmd, log, args.seconds, args.seconds + 5)
            else:
                subprocess.run(cmd, timeout=args.seconds + 60, capture_output=True)
                samples = [int(m.group(1)) for m in FPS.finditer(log.read_text("utf-8", "replace"))]
                took = None
            kept = samples[15:]
            entry = {"condition": name, "round": k, "samples": len(samples), "kept": len(kept),
                     "median_fps": statistics.median(kept) if kept else None,
                     "mean_fps": round(statistics.fmean(kept), 1) if kept else None,
                     "min_fps": min(kept) if kept else None}
            result["runs"].append(entry)
            print(json.dumps(entry), flush=True)
    (out / "fps.json").write_text(json.dumps(result, indent=1), "utf-8")


if __name__ == "__main__":
    main()
