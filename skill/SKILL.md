---
name: calque
description: Show work in Calque, the application where the person tries what their agents deliver and leaves notes. Read it as soon as some work can be played, looked at, listened to or compared (combat, level, balancing, interface, drawing, animation, sound, written rule), as soon as there is something to present or to have decided (audit, research, results, proposal, form), before going back to work already shown, and whenever the person mentions Calque, a deliverable, their notes or their feedback, asks to see something or to tidy the list. Also in French - livrable, notes, retours, ranger la liste.
---

# Showing work in Calque

Calque is a Windows application, installed on the computer of the person you work with. You prepare a folder, with a `depot.json` file that describes it, and Calque shows it in its window: a game is played there, a page opens there, a drawing is looked at up close. The person tries it, and leaves a note attached to what they are looking at, photos included. When they tell you to, you go and read it.

## The language

Calque's own buttons are in English. **Everything you write for the person is in the language they speak to you**: the subjects, the folders, `titre`, `change`, the questions, the documents, `CALQUE.md`, the captions, the words on an image. They write to you in French? The whole delivery is in French. In Japanese? In Japanese. Never switch to English because this guide is in English, or because the examples are.

- The field names of `depot.json` and the names of the views (`sujet`, `vues`, `jouer`, `page`…) are commands, not words to read: leave them as they are.
- A document says its language in its first line, `<html lang="fr">`. Calque's own words in it (“Your answer will be saved in your note.”) follow.
- The person changes language along the way? Follow them, in new deliveries. A subject keeps its name.
- Several people read the deliveries? The project sheet says which language to use.

## For a new project

Calque is the same for every game. What belongs to this one is in its sheet, `CALQUE.md`, at the root of the project: what is judged here, the names of the subjects and their folders, which view shows which work, and how the person wants to be spoken to.

**Read it again before each delivery.** Where it contradicts what follows, the sheet is right.

It does not exist yet? Start there, before delivering anything:

1. **Write it** by reading the project. [fiche.md](fiche.md) explains how.
2. **Add a line to the project's rules**, in the file agents read when they arrive (`AGENTS.md`, `CLAUDE.md`…), so that later conversations know it too: “Whatever is played, looked at, listened to or decided is shown in Calque. Before delivering, read `CALQUE.md` and the `calque` skill.”
3. **Deliver it to Calque.** It is your first delivery, and the proof that everything works between the two of you.
4. **Say so in one sentence**, and go on with your work.

## The commands

Calque writes where it is in a small file, always in the same place. With Git Bash:

```bash
CALQUE="$(cat "$LOCALAPPDATA/Calque/programme.txt")"
"$CALQUE" --notes
```

With PowerShell:

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$calque = Get-Content "$env:LOCALAPPDATA\Calque\programme.txt" -Encoding UTF8
& $calque --notes | Out-String
```

| Command | What it does |
|---|---|
| `--deposer <folder>` | Delivers: checks the folder, then stores a copy. Calque goes back to its home screen on its own and shows it there. If it was closed, it opens, minimised in the taskbar. |
| `--verifier <folder>` | Says what a delivery is missing, without storing anything. |
| `--notes [subject or thread]` | Gives the notes waiting for a follow-up, and where their photos are. |
| `--montrer <subject>` | Brings Calque to this subject, without covering the other windows. `--vue dessins` picks the view, and `--element "The shop"` the image, the map or the chapter. With no subject, says what it can show. |
| `--accueil` | Brings Calque to its home screen, where the person sees what is new and what is waiting for them. A delivery already does it. |
| `--rangement` | Gives the list on the left as the person sees it: its folders, its workstreams, and what is in each one. |
| `--revue` | Helps put the list back in order: what no longer opens, what is out of date, what to group, and what each subject shows. |
| `--ranger <subject> --dossier <name>` | Puts one or more subjects in a folder of the list. `Archives` archives them, `none` takes them out. |
| `--chantier <name>` | After `--ranger`, with or without `--dossier`: puts them in a workstream, the goal they serve together. `none` leaves them on their own. |
| `--force` | After `--ranger`: also moves what the person arranged themselves. **Only when they asked you for it.** |
| `--skill .` | Updates this skill, after a new version of Calque. `CALQUE.md` does not change. |

None of them covers the person's windows or takes their keyboard. A name with a space goes in quotation marks. If `programme.txt` is missing, look for `Calque.exe` on the computer, or ask the person to open it once. If you work on another machine than theirs, you can neither deliver nor read their notes: say so.

## Delivering work

1. **Read the notes** that are waiting. They come before anything new.
2. **Choose the subject, the goal it serves (`chantier`) and the view**, with the sheet. A delivery asks one or two questions, the ones that move things forward. It does not tell the story of your day.
3. **Prepare a folder outside the project**, in the temporary folder for example: your files and `depot.json`. The format is in [depot.md](depot.md). Read [document.md](document.md) too for what is read in a page: Calque provides its style. And [jeu.md](jeu.md) for a game played in the window.
4. **Look at it as they will see it**: each image, the page at Calque's width, in light and in dark, the game run without a window and what it writes. What you could not try, say it in `change`.
5. **Deliver**, after a `--verifier`. The command refuses an incomplete folder and says why. Read its “Worth knowing” lines too: they say what the person already has next to it, and this is the moment to name in `remplace` what your work makes out of date. **You have nothing else to run**: Calque goes to its home screen by itself, and the person finds your delivery there as soon as they open the window again.
6. **Let them know in one sentence**: what to try, in which subject and which folder, and what you want to know. “The fight with two healers is in Calque, in the “Combat” folder, under “Fights”: does it drag?”

**Deliver as soon as you have something to show**, without waiting to be asked. The home screen puts your delivery forward with its image, its `titre`, its `change` and the number of your questions: these are what make someone want to open it. Take care of them, and choose the image with `image` in `depot.json`.

**Send them to Calque, always**, whenever you invite the person to read, try or answer something that is in it, even an old delivery. Name the subject as the list shows it, and its folder: they open Calque and find it there. Never show the same work another way instead, in a page of the chat, an artifact or a file to open: what they would answer in that copy never reaches Calque, nor you.

`--montrer` leads to a precise subject. It is for when the person asks to see something, not after each delivery: the home screen takes care of that, and shows the rest too. If they are using Calque at that moment, it waits, or offers it to them, instead of changing under their eyes.

## Choosing the view

Show what has to be decided, not everything you did.

| What has to be judged | The view | What makes it useful |
|---|---|---|
| A feeling, a rhythm, a fight, a menu | `jouer` | One button per situation, starting just before what has to be seen. The person should never have to recreate a situation to judge it. |
| An audit, some research, a proposal, choices to make | `page` | A document in Calque's style: [document.md](document.md). The result in one sentence, on an image of the subject; the question right after, which the person answers by touching an answer; the detail, folded. |
| Numbers, balancing, several options | `page` | A document too. Everything side by side, before and after, the difference visible without arithmetic. The numbers come from games played by the machine: say how many. |
| A layout: level, board, route | `carte` | Each place says why it is there. When a character walks around, the map and the game talk to each other. |
| An image, an interface, a character | `dessins` | At the size of the game, on its real background, next to what already exists. |
| A movement, an effect, a sequence | `film` | Short, at the speed of the game. |
| A sound, a piece of music | `musique` | One title per piece. A noise that goes with a gesture is better judged in the game. |
| A rule, a short text | `fiche` | One page at most: what changes first, then an example with numbers. |

- A subject brings several views together, and one button goes from one to the other. A fight to play and, behind it, the result of a thousand similar fights explain each other: put them in the same subject.
- In the list, a small sign says what each subject is: a game, a question, a document, a film, a sound, images. Calque works it out from the views; there is nothing to declare. A page is a question as long as the person has not answered it: ask for real with a `trancher` card, not in the middle of a paragraph.
- Several options are shown together, in a single delivery, with the one you recommend and why.
- A view replaces the previous one of the same kind. Deliver again only what changed.

## Reading the notes

The person's note saves itself as they write, and stays attached to the view. Nothing is sent to you: they tell you to go and read them, when they are done. Don't watch, don't wait: go on with your work. And read them on your own too before going back to a subject already shown.

`--notes` gives everything that is waiting for a follow-up; `--notes "Fights"`, the notes of a subject; `--notes "Rules"`, the ones left on what that thread delivered. For each one:

- the answers touched in your page, each under its question and word for word;
- what they wrote on a block of your page (a paragraph, a picture, a row of a table), under the first words of that block and the title it is under;
- the text, with the image, the moment of the film or the place in the game the person was looking at while writing;
- the paths of their photos. Open them: they often show what the text does not say.

Answer with a new delivery of the same subject, whose `change` starts with what they asked for. The note stops waiting when a new version of its view has arrived.

“All good” means finished: don't go back to it without a new reason.

A note is sometimes about your way of showing: “too much text”, “always put the old one next to it”. Then correct `CALQUE.md` right away, in their words, so that the next deliveries take it into account.

## Keeping the list tidy

The list on the left is the person's desk. Keeping it in order is your job, not theirs: they can tidy it with the mouse, but they should never need to.

### Each agent, when it delivers

- **Name the goal**, with `chantier`: `"chantier": "Fights you can follow"`. A workstream (`chantier`) is one goal, and every subject that leads to it. **A new try for the same goal goes in the same workstream**: trial 11 joins the first ten. The list shows them on one line, the latest in front, the earlier ones folded behind it. What the person has not opened yet always shows at the top of the list, under “Now”, one line per subject. Name what is wanted, not what you deliver: “Fights you can follow”, not “Trial 11”.
  - A new subject without one is refused. The answer gives the goals in progress, the most alike first: take one of these names, or write a new one if the goal is new.
  - A subject that already has one has nothing to say again.
- **Name the folder**, with `dossier` in `depot.json`: `"dossier": "Combat"`. The subject goes there on arrival.
- **Reuse the folders that exist.** Look at `--rangement` before inventing one. One per area of the game, three to seven in all, with a short and common name: Combat, Creatures, Characters, Places, Items, Interfaces, Sounds, Documents, in the person's language. Calque gives it its icon and colour from that name, in English and in French.
- **Go back to a subject that exists**, rather than opening one next to it. A new subject is a new thing to follow, not a new step.
- **Say what you replace**, with `remplace`: `"remplace": ["The old test"]`. That subject goes to “Archives”. You may have forgotten it, or another agent delivered it: `--verifier` gives you what is already in the same folder.
- **What is already in a folder stays there**, unless you archive it or the person asks.
- **What the person arranged with the mouse is theirs.** No delivery moves it, and `--ranger` refuses to. `--force` is for when they asked you for that change, in their own words, and what it moves then counts as arranged by them. Never use it to get past a refusal.
- **Read the end of the answer** to `--deposer`: up to three lines say what is to tidy right around your delivery, each with its command.

Nothing is ever erased, and a new delivery brings a subject back out of the archives on its own.

### The lead agent, from time to time

Each one only sees its own work. Someone has to see the whole: it is the agent that coordinates the others, the one the person usually talks to. If you work alone, it is you. The project sheet says who it is.

It reviews the list when a stage ends, when several deliveries have arrived since the last time, when the game changes shape, and when the person says “tidy the list”:

1. **Run `--revue`.** It starts with what is wrong, then gives each subject with what it shows, from when, and by whom.
2. **Repair what is under “To fix”.**
   - *No longer opens*: deliver a version that opens, or archive.
   - *Its program changed*: the text describes an old version. Deliver it again with the right `change`.
   - *Nothing new to play*: the game probably no longer knows how to open on a situation. Repair that in the game, before the next documents: [jeu.md](jeu.md).
   - *A note is waiting*: pass it on to the agent that delivered.
3. **Group what is under “Workstreams and folders”.** Each line gives the command that corrects it; you decide whether it is right.
   - *Look like the same goal*: one goal has two names. Join them, unless they really are two.
   - *Has no workstream*: put it with the goal it serves, or give it its own. Don't settle for the name of the subject when several of them serve one goal.
   - *No delivery for a week*: reached or abandoned, archive it; waiting for the person, leave it.
   - *Too many lines*: seven at most in a folder. Group first, archive next.
4. **Go through each subject**, and ask yourself whether it is still true, and whether it is still useful. Archive an abandoned option, a proposal already decided or already done, a document that another one contradicts, a subject where all is good and nothing more is planned: `--ranger "The old test" --dossier Archives`. If you don't know, ask the agent that delivered it, or leave it.
5. **Compare with the recent work.** What has been done and can be played, looked at or listened to, but is not in Calque, is asked from its author.
6. **Tell the person in two sentences** what you grouped, what you archived and what is missing.

It does not tidy in place of the others: when an agent always forgets the same thing, it corrects the sheet, or the project's rules.

## What does not change

- Don't touch the deliverables folder by hand. A delivery and a note already stored are neither changed nor erased: a correction is a new delivery.
- Don't run `Calque.exe` without a command, nor the game, on the person's screen unless they asked: a window popping up takes their keyboard. The commands leave Calque where it is. Godot runs without a window and without sound with `--headless`.
- Say what is approved, what you propose, and what has not been tried yet.
