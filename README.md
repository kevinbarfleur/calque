<h1><picture><source srcset="branding/icon-dark-theme.svg" media="(prefers-color-scheme: dark)"><img src="branding/icon.svg" width="44" align="top" alt=""></picture> Calque</h1>

**One window to try everything your AI agents make, and to tell them what you think.**

Play the build, read the report, compare the drawings, listen to the music. Leave a note right on the spot. Your agent reads it and comes back with the next version.

[**Download for Windows**](https://github.com/kevinbarfleur/calque/releases/latest) · [Get started](#get-started) · [The guide agents read](skill/SKILL.md)

![Calque's home screen: what your agents delivered, the newest first. A game to play, a document, drawings, and how many questions are waiting for you.](docs/calque.png)

## Why it exists

Working with agents, making things is no longer the slow part. **Looking at them is.**

An agent finishes a level, another one a balance report, a third one four versions of a menu. One is a program in some folder, one is a web page, one is an image in the middle of a conversation. You have to find each one, open it, remember which version is the latest, then go back to the chat and explain in words: “the second paragraph, no, the one under the table”.

Calque was born while making a video game with several agents at once, when that became the whole day. It puts all of it in one place:

- **Every result arrives in the same window**, whichever agent made it, and opens there.
- **What you think stays attached to what you were looking at**: that paragraph, that second of the film, that corner of the level.
- **Your agents know how to use it.** You do not file anything, or copy and paste feedback.

## How it works

<img src="docs/loop.svg" width="900" alt="Your agent delivers its work into Calque. You try it there and leave notes. Your agent reads them, and delivers the next version.">

You keep talking to your agent where you always do. Calque never sends anything to it: when you have finished looking, you say “I left you notes”. That is why it works with any agent.

## What you can do in it

**See what is new.** The home screen shows the latest deliveries, what changed, and the questions waiting for you. When something arrives, Calque goes back there on its own, without jumping in front of what you are doing.

**Open everything from one place.**

| View | What it is for |
|---|---|
| Play | A Godot game or level, playing inside the window. One button per situation: the same fight with the old rule, then the new one. |
| Map | The plan of a level. With one small script added to the game, it shows where the player is and can take them elsewhere. |
| Drawings | Images, screens and characters, looked at up close. |
| Page | A report, a study, a proposal or a form, or any web page your agent writes. |
| Film, Music | Played in the window. A note remembers the second you were at. |
| Text, Program | A short written rule, or a tool that opens in its own window. |

One subject holds several views. You go from the level to its plan, then to its numbers, in one click.

**Leave a note on anything.** Point at a paragraph, a picture or a row of a table, and write. Your notes line up on the right; click one to go back to its place. You can add a photo of the view, or paste an image. Questions in a document are answered with a click, and the answer goes into your note.

![A document in Calque. Two parts of the page carry a numbered note, and the notes are listed on the right, under the answer given to the question.](docs/notes.png)

**Never wonder which version you are looking at.** Each new delivery takes the place of the previous one, and the older ones stay one click away, under the title.

**Know where to look.** Everything you have not opened yet is at the top of the list, under “Now”, then what moved in the last three days. Everything that serves the same goal, the first try and the tenth, stays on one line, with the latest in front.

**Keep the list tidy, or let your agents do it.** Subjects live in folders. Each agent says which goal its work serves and what it replaces, and what is out of date goes to the archives. What you arrange with the mouse stays where you put it.

## How agents use it

An agent needs no plugin and no account: Calque is also a command, that opens no window. The agent puts its files in a folder, with a small `depot.json` that describes them:

```json
{
  "sujet": "Five archers",
  "chantier": "Fights you can follow",
  "fil": "Combat",
  "dossier": "Combat",
  "titre": "Archers aim at the weakest target",
  "change": "Each archer now picks the weakest enemy in range, not the closest.",
  "a_regarder": ["Is the fight easier to read?"],
  "vues": [
    { "vue": "jouer", "elements": [
      { "titre": "Old rule", "programme": "Game.exe", "arguments": ["--", "--rule", "old"] },
      { "titre": "New rule", "programme": "Game.exe", "arguments": ["--", "--rule", "new"] }
    ] },
    { "vue": "dessins", "elements": [ { "titre": "The tenth second", "fichier": "fight.png" } ] }
  ]
}
```

`Calque.exe --deposer <folder>` checks the folder and delivers it. If something is missing, it says what. Later, `Calque.exe --notes` gives your notes back, word for word:

```text
One note is waiting for a follow-up.

## The healer, view Page

What do we do with two healers?
→ They no longer heal each other

On “Together, they win 83 fights out of 100. A strong team should stay under 60.”:
Yes, that is the one that ruins the end of a fight.
```

(The commands and the fields have French names: Calque was first written in French. Agents do not mind, and you never see them.)

**You explain none of this.** A guide for agents is inside the program, and `--skill` puts it in your project, where agents look for such things. It teaches them how to deliver, which view to choose, how to write a document that reads well, how to read your notes and how to keep the list tidy. [Read it here](skill/SKILL.md).

## Get started

**1. Install Calque.** Download `Calque-Setup-<version>.exe` from the [latest release](https://github.com/kevinbarfleur/calque/releases/latest). It needs 64-bit Windows 10 or 11, and no administrator rights. Windows does not know this file and warns you: “More info”, then “Run anyway”, if you trust it.

**2. Paste this message to your agent**, where you talk to it about your project. Claude Code, Codex, Cursor, Copilot, Gemini or another: it only has to work on the same computer. Once per project.

```text
From now on, we use Calque in this project. It is a Windows application, installed on this computer:
you deliver your work to it, I try it, and I leave my notes there.

1. Find it. Its path is written in %LOCALAPPDATA%\Calque\programme.txt. If it is not there, look for
   Calque.exe on the computer.
2. From the root of the project, run it with “--skill .”. It opens no window: it puts its guide in
   .agents\skills\calque, and in .claude\skills\calque too.
3. Read the SKILL.md it has just put there, and do what it asks for a new project. Keep talking to me,
   and write what you deliver, in the language I use with you.
```

**3. Open Calque.** Your agent reads your project and delivers a first page, `CALQUE.md`: what there is to judge in your project, and how to show it to you. Correct it if it is wrong. The rest is in the application, behind the “?” at the bottom of the list.

## Good to know

- **It adapts to your project.** The application knows nothing about any game or any project: it shows folders. What is particular to yours is in `CALQUE.md`, which your agent writes and rereads, and which you can correct by hand. [An example](essais/combat/CALQUE.md), in French.
- **It is not only for games.** Playing inside the window is made for Godot, from version 4.4. Everything else, pages, images, films, sounds and programs, works for any project.
- **Your work stays on your computer.** No account, no server. Deliveries and notes are ordinary files, in a folder you can open.
- **It speaks your language.** Calque's own buttons are in English. What your agents write in it is in the language you use with them.
- **It is a real application**, not a web page: Rust and [GPUI](https://www.gpui.rs), in a single file.
- **Updating**: install the new version over the old one. Your deliveries, notes and settings stay. Then tell your agent: “Update the Calque skill.”

## Going further

- [skill/](skill/SKILL.md): the guide agents read, with [the format of a delivery](skill/depot.md), [a game in the window](skill/jeu.md) and [the documents](skill/document.md).
- [docs/DEVELOPING.md](docs/DEVELOPING.md): what is where in the code, how to build it, how to try it.
