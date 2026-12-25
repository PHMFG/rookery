# use with AI

The agent reads the same guides you do. Give it the skill or the address, and ask for the app. Both are for version [[version]] of Rookery.

[[card]]

## Skill

For agents that read skills, such as Claude Code. Run this in your project folder:

```bash
mkdir -p .claude/skills/rookery
curl -o .claude/skills/rookery/SKILL.md [[site]]/SKILL.md
```

[[copy the skill]]

[[end card]]

[[card]]

## llms.txt

For any other agent. It is the index of the guides, with the address of each one in Markdown.

```text
[[site]]/llms.txt
```

[[end card]]

## How to ask

Say what the app does, what appears on screen, and what it keeps. The agent chooses the components.

```text
Use the rookery skill. Build an app for macOS with a sidebar
and a mosaic of the photos in a folder I choose. I want to search
by name and open a photo large with a double click.
```

## What the agent gets

| File | What is in it |
| :- | :- |
| `SKILL.md` | How to start an app, the steps of the work, and where to read the rest |
| `llms.txt` | The list of guides, with a line about each one |
| `guides/` | The same guides as this site, in Markdown |
| `guides/reference/` | The names and types of each package, taken from the code |

## What to check

Ask the agent to run `cargo check` after each finished part. When it is done, open the app and see whether everything you asked for is on screen: code that compiles can still be incomplete.
