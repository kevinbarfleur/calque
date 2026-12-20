# Calque's agent kit

What makes any agent started in a project that uses Calque know the tool, its stages and its rules, without reading the tool's history.
Claude Code, Codex and OpenCode get the same kit.

## What it installs

| In the project | Read by | From here |
| --- | --- | --- |
| `.agents/skills/calque/SKILL.md` | Codex, OpenCode | `skill/SKILL.md` |
| `.claude/skills/calque/SKILL.md` | Claude Code (it does not read `.agents/`) | the same file |
| `…/references/commands.md` | the agent, when it needs every option | the project's own `calque.py` help, split by section |
| a block in `AGENTS.md` and `CLAUDE.md` | every agent, every session | `block.md` |
| `.agents/forbidden.json` | the agent-config guard, before each shell command | `forbidden.json` |
| `calque.json` | `calque.py brief` | the command line's path and the gaps tracker |

```text
python -X utf8 -B scripts/init.py <project> --cli <path of calque.py> --gaps <tracker file>   # the first time
python -X utf8 -B scripts/init.py <project>                                                  # after a change here
python -X utf8 -B scripts/init.py <project> --check                                          # changes nothing
```

Installing again rewrites only what the kit owns: the two skill folders, the block between `<!-- calque:begin -->` and `<!-- calque:end -->` (every other byte of the document kept, its line endings included), the guard's rules it adds, and `calque.json`.
`--check` exits 1 when an installed file differs from what install would write, or when the skill names a command the project's `calque.py` does not have.

## Why it is this small

The kit follows what was found on 19 December 2026 about instructions for agents:

- An always-loaded file is kept to a few lines: long instruction files lower adherence and push agents into broad exploration ([Claude Code memory](https://code.claude.com/docs/en/memory), [Gloaguen et al., 2026](https://arxiv.org/abs/2602.11988v1)).
- The skill's body loads only when the task calls for it, its rules come first (a compacted conversation keeps a skill's head), and the long reference sits in one file it links to ([Agent Skills specification](https://agentskills.io/specification), [Claude Code skills](https://code.claude.com/docs/en/skills)).
- The rules that admit no exception are enforced, not written: Calque refuses commands above a place's stage and measures on a busy GPU, the guard refuses `--jouer`. Text alone is "context, not enforced configuration" (Claude Code memory).
- Plain words, no capitals or MUSTs, and one line saying to do the step asked and nothing more: strong wording makes recent models over-apply rules and over-build ([Claude prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)).

## Changing it

Edit `skill/SKILL.md`, `block.md` or `forbidden.json` here, run `init.py <project>`, then `init.py <project> --check`.
`{{cli}}` and `{{gaps}}` are filled from the project's `calque.json`.
A command the skill names must exist in the project's `calque.py`; `--check` says which one does not.
Test a change with a fresh agent given an ordinary request that does not name Calque: it should find the skill, read the stage, use Calque's commands, stop its game, and write no script of its own.
