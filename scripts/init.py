"""Install Calque's agent kit into a Godot project, or check that it is installed as this repository gives it.

    python -X utf8 -B scripts/init.py <project> [--cli experiences/calque/calque.py] [--gaps <tracker file>]
    python -X utf8 -B scripts/init.py <project> --check

The kit (agents/ in this repository) is what makes any agent started in the project know Calque:

    .agents/skills/calque/            the skill, read by Codex and OpenCode
    .claude/skills/calque/            the same skill for Claude Code, which does not read .agents/
    AGENTS.md, CLAUDE.md              a short block between <!-- calque:begin --> and <!-- calque:end -->
    .agents/forbidden.json            the rules the agent-config guard enforces (never --jouer)
    calque.json                       the project's command line, gaps tracker and the application's launcher, read by
                                  `calque.py brief`

The skill's references/commands.md is the project's own `calque.py` help, split by section, so it is always the
commands this project really has. Installing again replaces only what the kit owns; --check changes nothing and
exits 1 when an installed file differs from what install would write, or when the skill names a command the
command line does not have.
"""
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

KIT = Path(__file__).resolve().parents[1] / "agents"
BEGIN, END = "<!-- calque:begin -->", "<!-- calque:end -->"
NOTE = ("<!-- Installed by Calque's init (scripts/init.py in the Calque repository) from agents/skill/. "
        "Change it there and run init again; an edit here is lost. -->")


def help_text(project, cli):
    r = subprocess.run([sys.executable, "-X", "utf8", "-B", str(project / cli)], capture_output=True, cwd=project)
    if r.returncode != 0 or not r.stdout.strip():
        sys.exit(f"{cli} gave no help: {r.stderr.decode('utf-8', 'replace')[-300:]}")
    return r.stdout.decode("utf-8").replace("\r\n", "\n")


def commands_md(help):
    """The help split at its section titles (lines at the margin), with a table of contents first."""
    sections, title, lines = [], "Commands", []
    for line in help.rstrip().split("\n"):
        if line and not line[0].isspace() and lines and any(l.strip() for l in lines):
            sections.append((title, lines))
            title, lines = line.strip(), []
            continue
        lines.append(line)
    sections.append((title, lines))
    out = [NOTE, "", "# Calque's commands", "",
           "The project's own `calque.py` help, split by section. Every command prints JSON; a refusal prints",
           "`{error, code, message, repair}` and exits 3.", "", "## Contents", ""]
    for i, (t, _) in enumerate(sections):
        out.append(f"{i + 1}. [{_short(t)}](#{_anchor(i, t)})")
    for i, (t, body) in enumerate(sections):
        out += ["", f'<a id="{_anchor(i, t)}"></a>', f"## {i + 1}. {_short(t)}", ""]
        if t != "Commands" and len(t) > len(_short(t)):
            out += [t, ""]
        out += ["```text", *[l for l in _trim(body)], "```"]
    return "\n".join(out) + "\n"


def _short(title):
    return re.split(r"[(:]", title, 1)[0].strip() or title


def _anchor(i, title):
    return f"s{i + 1}-" + re.sub(r"[^a-z0-9]+", "-", _short(title).lower()).strip("-")


def _trim(lines):
    while lines and not lines[0].strip():
        lines = lines[1:]
    while lines and not lines[-1].strip():
        lines = lines[:-1]
    return lines


def rendered(project, cfg):
    skill = (KIT / "skill" / "SKILL.md").read_text("utf-8").replace("{{cli}}", cfg["cli"]).replace(
        "{{gaps}}", cfg.get("gaps") or "the project's tracker")
    head, sep, body = skill.partition("\n---\n")
    skill = head + sep + "\n" + NOTE + "\n" + body
    block = (KIT / "block.md").read_text("utf-8").replace("{{cli}}", cfg["cli"]).replace(
        "{{gaps}}", cfg.get("gaps") or "the project's tracker").strip()
    files = {}
    refs = commands_md(help_text(project, cfg["cli"]))
    for root in (".agents/skills/calque", ".claude/skills/calque"):
        files[f"{root}/SKILL.md"] = skill
        files[f"{root}/references/commands.md"] = refs
    return files, block


def with_block(text, block):
    """The document with the kit's block, every other byte as it was: the block takes the file's line ending (a
    CLAUDE.md mixing LF and CRLF had two lines rewritten by a normalising install, 19 December 2026)."""
    nl = "\r\n" if text.count("\r\n") * 2 > text.count("\n") else "\n"
    block = block.replace("\r\n", "\n").replace("\n", nl)
    if BEGIN in text and END in text:
        start = text.index(BEGIN)
        end = text.index(END) + len(END)
        return text[:start] + block + text[end:]
    return (text.rstrip("\r\n") + nl + nl if text.strip() else "") + block + nl


def with_rules(policy, rules):
    policy = dict(policy)
    have = {r.get("match") for r in policy.get("refuse", [])}
    policy["refuse"] = policy.get("refuse", []) + [r for r in rules if r["match"] not in have]
    return policy


def skill_commands_missing(skill, help):
    """Commands the skill names (`calque <verb>`, `game <verb>` in code) that the help does not list."""
    verbs = set(re.findall(r"`(?:calque )?(game [a-z_]+|[a-z_]+)(?=[ `])", skill))
    known_top = set(re.findall(r"(?m)^    ([a-z_]+)\b", help))
    known_game = set(re.findall(r"(?m)^    game ([a-z_]+)\b", help))
    # words the skill puts in code that are not commands: the stages, the tool's own name, an answer's keys, and the
    # application's own remote (appctl, installed beside Calque.exe)
    not_commands = {"calque", "repair", "ok", "plan", "volumes", "dressing", "life", "play", "delivery", "appctl"}
    missing = []
    for v in sorted(verbs):
        if v.startswith("game "):
            if v[5:] not in known_game:
                missing.append(v)
        elif v not in not_commands and v not in known_top:
            missing.append(v)
    for v in re.findall(r"(?m)^calque ([a-z_]+)(?: (game [a-z_]+))?", skill):
        top = v[0]
        if top != "game" and top not in known_top:
            missing.append(top)
    for g in re.findall(r"calque game ([a-z_]+)", skill):
        if g not in known_game:
            missing.append("game " + g)
    return sorted(set(missing))


def read(path):
    try:
        return path.read_bytes().decode("utf-8")
    except OSError:
        return None


def write(path, text):
    """Keeps the file's line endings."""
    old = read(path)
    if old is not None and "\r\n" in old:
        text = text.replace("\r\n", "\n").replace("\n", "\r\n")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode("utf-8"))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("project", type=Path)
    ap.add_argument("--cli")
    ap.add_argument("--gaps")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    project = a.project.resolve()
    cfg_file = project / "calque.json"
    cfg = json.loads(read(cfg_file) or "{}")
    if a.cli:
        cfg["cli"] = a.cli
    if a.gaps:
        cfg["gaps"] = a.gaps
    if not cfg.get("cli"):
        sys.exit("give --cli <path of calque.py in the project> the first time")
    # where the person looks at what agents hand over: the installed application (scripts/install.ps1, 20 December
    # 2026; an agent had pointed to the older web Atelier)
    cfg["app"] = "%LOCALAPPDATA%/Programs/Calque/Calque.exe"
    if not (project / cfg["cli"]).is_file():
        sys.exit(f"{cfg['cli']} is not a file of {project}")
    files, block = rendered(project, cfg)
    rules = json.loads((KIT / "forbidden.json").read_text("utf-8"))["refuse"]
    want = {k: v for k, v in files.items()}
    want["calque.json"] = json.dumps(cfg, indent=2, ensure_ascii=False) + "\n"
    for doc in ("AGENTS.md", "CLAUDE.md"):
        text = read(project / doc)
        if text is not None or doc == "AGENTS.md":
            want[doc] = with_block(text or "", block)
    policy_file = project / ".agents" / "forbidden.json"
    policy = json.loads(read(policy_file) or "{}")
    want[".agents/forbidden.json"] = json.dumps(with_rules(policy, rules), indent=2, ensure_ascii=False) + "\n"

    differ = [p for p, text in want.items()
              if (read(project / p) or "").replace("\r\n", "\n") != text.replace("\r\n", "\n")]
    exact = {"AGENTS.md", "CLAUDE.md"}   # written byte for byte, their own line endings kept
    missing = skill_commands_missing(files[".agents/skills/calque/SKILL.md"], help_text(project, cfg["cli"]))
    if a.check:
        for p in differ:
            print(f"differs from the kit: {p}")
        for m in missing:
            print(f"the skill names a command the command line lacks: {m}")
        if differ or missing:
            print("run: python -X utf8 -B scripts/init.py <project> (from the Calque repository)")
            return 1
        print(f"Calque's kit is installed as given ({len(want)} files)")
        return 0
    if missing:
        sys.exit("the skill names commands the command line lacks: " + ", ".join(missing))
    for p in differ:
        if p in exact:
            (project / p).write_bytes(want[p].encode("utf-8"))
        else:
            write(project / p, want[p])
        print(f"wrote {p}")
    print(f"Calque's kit installed in {project} ({len(differ)} files written, {len(want) - len(differ)} already as given)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
