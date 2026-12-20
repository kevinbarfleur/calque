"""Re-extract the crates duplicated from Hideout at one commit, and apply the documented renames.

    python -X utf8 -B scripts/sync_upstream.py [--hideout <checkout>] [--commit <sha>] [--check]

The crates listed in CRATES are copied from Hideout's committed tree (never from its working
tree, where other agents have work in progress), replacing the local copy entirely. RENAMES are
the only changes allowed on a duplicated crate: product-specific names, so that Calque's
environment variables, profile directory and control pipe never collide with Hideout's.

--check extracts into a temporary directory and reports every file that differs from the local
copy, without writing anything: it is how to see whether a duplicated crate was edited by hand.
The commit used is recorded in UPSTREAM.md, which this script rewrites on a real sync.
"""
import argparse
import filecmp
import io
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_HIDEOUT = Path.home() / "Documents" / "GitHub" / "hideout"
CRATES = ["native/crates/ui", "native/crates/control"]
FILES = ["native/rust-toolchain.toml"]
# (crate, pattern, replacement). Applied to every text file of the crate, in order.
RENAMES = [
    ("native/crates/control", "HIDEOUT_", "CALQUE_"),
    ("native/crates/control", "local-workspace-native", "calque"),
    ("native/crates/control", "local-workspace-control-", "calque-control-"),
    # the desktop executable is calque.exe (20 December 2026): appctl launch finds it beside itself
    ("native/crates/control", '"desktop.exe"', '"calque.exe"'),
    ("native/crates/control", '        "desktop"\n    };', '        "calque"\n    };'),
    ("native/crates/control", "by default the `desktop` binary beside `appctl`", "by default the `calque` binary beside `appctl`"),
]
TEXT = {".rs", ".toml", ".md", ".json", ".svg", ".txt"}


def extract(hideout: Path, commit: str, into: Path) -> None:
    data = subprocess.run(["git", "-C", str(hideout), "archive", "--format=tar", commit, *CRATES, *FILES],
                          capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        tar.extractall(into, filter="data")
    for crate, pattern, replacement in RENAMES:
        for path in (into / crate).rglob("*"):
            if path.is_file() and path.suffix in TEXT:
                text = path.read_text("utf8")
                changed = text.replace(pattern, replacement)
                if changed != text:
                    path.write_text(changed, "utf8", newline="")


def differences(a: Path, b: Path) -> list[str]:
    out = []
    for rel in sorted({p.relative_to(a) for p in a.rglob("*") if p.is_file()} |
                      {p.relative_to(b) for p in b.rglob("*") if p.is_file()}):
        pa, pb = a / rel, b / rel
        if not pa.exists():
            out.append(f"only here: {rel}")
        elif not pb.exists():
            out.append(f"only upstream: {rel}")
        elif not filecmp.cmp(pa, pb, shallow=False):
            out.append(f"differs: {rel}")
    return out


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--hideout", type=Path, default=DEFAULT_HIDEOUT)
    parser.add_argument("--commit")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    upstream = (ROOT / "UPSTREAM.md").read_text("utf8")
    recorded = re.search(r"\| Commit \| `([0-9a-f]{40})`", upstream).group(1)
    commit = args.commit or (recorded if args.check else
                             subprocess.run(["git", "-C", str(args.hideout), "rev-parse", "HEAD"],
                                            capture_output=True, text=True, check=True).stdout.strip())
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        extract(args.hideout, commit, tmp)
        if args.check:
            diffs = []
            for crate in CRATES:
                diffs += [f"{crate}: {d}" for d in differences(ROOT / crate, tmp / crate)]
            for f in FILES:
                if not filecmp.cmp(ROOT / f, tmp / f, shallow=False):
                    diffs.append(f"differs: {f}")
            print("\n".join(diffs) if diffs else f"identical to Hideout {commit[:7]} with the documented renames")
            return 1 if diffs else 0
        for crate in CRATES:
            shutil.rmtree(ROOT / crate, ignore_errors=True)
            shutil.copytree(tmp / crate, ROOT / crate)
        for f in FILES:
            shutil.copy2(tmp / f, ROOT / f)
    if commit != recorded:
        (ROOT / "UPSTREAM.md").write_text(upstream.replace(recorded, commit), "utf8", newline="")
    print(f"synced {', '.join(CRATES)} from Hideout {commit[:7]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
