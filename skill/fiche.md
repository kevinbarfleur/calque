# Writing the project sheet

`CALQUE.md`, at the root of the project, says how Calque is used **here**. It fits on one page. You write it once, you read it again before each delivery, and the person corrects it by hand whenever they want. It is what makes a fight, a shop or a cliff not be shown the same way.

Write it in the person's language, since they read and correct it.

## Where it comes from

From the project, not from your habits. Read what it already says: `CLAUDE.md` or `AGENTS.md`, the `README`, the design documents, `project.godot` (2D or 3D, starting scene, window size), the main scenes and scripts, the latest commits. Run the game without a window to know what works today.

Don't ask a question whose answer is in the project. What you had to guess goes under “To decide”, with what you are doing in the meantime: the person corrects faster than they answer.

## What it says

1. **The game**, in two or three sentences: what the player does, how the scene is seen, how far the project is.
2. **What is judged**: the three to five questions that keep coming back in this particular game. This is the heart of the sheet. A good question would be absurd for another kind of game.
3. **The subjects**, with their exact names, and the folder each one goes in. A subject is a thing in the game that is followed from version to version, not a task or a date. Between three and eight to start with. A folder is an area of the game.
4. **When I work on… I show…**: for each kind of work, the subject, the view, and what it must contain so that a decision can be made.
5. **How the game opens**: the export command, the arguments that lead straight to a situation, what `Calque.dire` writes. If there is no way to start from a precise situation, that is the first thing to add to the game: [jeu.md](jeu.md) explains how.
6. **The style of the game**: its colours, its font and its words, for whatever shows the game. Documents already have their own, Calque's: [document.md](document.md). Only say where their images come from, and the `--ambiance` of each subject.
7. **Who reviews the list**, and when: the lead agent, the one that coordinates the others. [SKILL.md](SKILL.md) says how, under “Keeping the list tidy”.
8. **What the person wants**, in their words, with the date. Nothing that you deduced. And the language of the deliveries, if several people read them.
9. **To decide**.

Before keeping it, read it as if you knew nothing about the project: would you know what to deliver tomorrow? Remove every sentence that would be true for any game.

## An example: a 2D auto-battler

The game is invented. Take its form and its precision, not its content.

```markdown
# Calque, in this project

**The game.** A 2D auto-battler, seen from above. Between two fights, you buy units and place them on a board
of 9 by 5 squares. The fight then plays by itself, in about thirty seconds. Eighteen units out of thirty can
fight, the shop works, there is no sound yet.

## What is judged
- Do you understand why you won or lost, without reading the rules again?
- Does one team win too often, or never?
- Do you want to change your team after a defeat?
- Does the fight drag?

## The subjects
- Folder Combat: “Fights”, “Balancing”, “Rules”.
- Folder Units: “Units”.
- Folder Interfaces: “The shop”, “The interface”.

## When I work on… I show…
| Work | Subject | View | What is in it |
|---|---|---|---|
| A unit, a power, a combat rule | Fights | `jouer` | Three fights at most, seed 7, each chosen because the change shows in it. When a rule changes, the same fight with the old one. |
| Balancing | Balancing | `page` | Team against team, the share of wins over 1,000 fights, before and after. In colour, what goes above 60%. Under the table, how long the fights last. |
| | Balancing | `jouer` | The most unfair fight of the thousand, with its seed. |
| Gold, prices, rounds | The shop | `jouer` | One start at round 1, another at round 6 with 20 coins. |
| | The shop | `page` | Gold earned and spent, round by round, for three ways of playing. |
| The drawing of a unit | Units | `dessins` | On the real board, at its size, in both team colours, next to three units already approved. |
| An animation, an effect | Units | `film` | In a real fight, then four times slower. |
| A screen | The interface | `dessins` | One drawing per state: empty, full, hovered, too expensive. As soon as it works, `jouer`. |
| A rule to decide | Rules | `fiche` | What changes, then a fight told blow by blow, with the numbers. |

## How the game opens
- Export: “Windows” preset. `godot --headless --path . --export-release "Windows" <folder>/jeu/Game.exe`
- `-- --combat <1 to 12> --seed <number>`: a fight, right away. `-- --round <number> --gold <number>`: the shop.
- `--headless -- --simulate 1000`: a thousand fights of each kind with no image, the results in JSON.
- `Calque.dire` writes: “round 6, fight 2, seed 7, at 14 s, blue team is winning”.

## The style of the game
Background `#17161c`, orange team `#e58a5c`, blue team `#62a9d8`. Font: `interface/fonts/`.
We say “round”, “unit”, “seed”. No red and green to compare: those are already damage and healing.
A document opens on the board, redrawn with the images from `units/`, at the moment it talks about. `--ambiance: #4a4560`.

## Who tidies
The “Production” conversation, which hands out the work: `--revue` at the end of each stage, and after each
export that changes the game's arguments.

## What the person wants
- “Show me the fight, not a paragraph about the fight.” (12 March)
- No window opened while they are working. (12 March)

## To decide
- A draw after 60 seconds: counted as a defeat for both sides, in the meantime.
```

## For another kind of game

The form stays, what is judged changes:

- **Exploring, in 2D or 3D.** Do you know where to go, do you want to go and see? The `carte`, where each place says why it is there, and `jouer` with a start for each important place. The game and the map talk to each other.
- **Skill, platforming.** Does the gesture feel good? `jouer`, one button per passage, and two settings of the same jump to try one after the other.
- **Cards, turn-based.** Is there a real choice? `jouer` from a given hand or position, and a `page` showing what is really played over thousands of games.
- **Management.** Does the game run out of breath? `jouer` at the tenth then at the fortieth minute, and a `page` that unrolls a whole game.
- **Story.** Do you want to know what happens next? `jouer` from the scene, and a `fiche` with the text alone.

## Once written

Deliver it to Calque: subject “The project sheet”, folder “Documents”, view `fiche`, and the questions from “To decide” in `a_regarder`. Go on with your work without waiting for the answer.

Correct it as soon as a note is about your way of showing, a subject is born, the folders of the list change, or the game learns to open another way. If it goes over one page, it is telling a story: cut.
