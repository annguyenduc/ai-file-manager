# Agent panel

[← README](../../README.md#english) · [Docs index](../README.md#english)

![The Agent panel suggesting how to organize a folder (Vietnamese interface)](../images/agent.png)

The *Agent* section of the right-hand pane is a terminal window connected straight to the real CLI: Claude Code (command `claude`) or Antigravity CLI (command `agy`). Usage counts against your own account.

**First-time setup** — on a PC with neither CLI the panel shows *Set up the Agent* with two buttons, and Settings › Agent has one card per CLI:

1. **Install** opens a PowerShell window that runs the official command, shown on the card first: `irm https://claude.ai/install.ps1 | iex` for Claude Code, `irm https://antigravity.google/cli/install.ps1 | iex` for Antigravity CLI. No administrator rights are needed, and the app notices by itself when the program is there.
2. **Sign in** opens `claude auth login` (finish in the browser; a Claude Pro, Max, Team or Enterprise plan or a Console account is required) or starts `agy`, which signs in with your Google account on its first run.
3. Type your request in the panel.

The card also shows the version, the path, whether Claude Code is signed in, and has *Update*, *Settings file* (the CLI's own `settings.json`, in Notepad) and *Check again*. Nothing is downloaded or run before you press a button.

- The CLI runs in the folder you are viewing, or at the project root when that folder belongs to a project with a brain (below). Moving elsewhere does not move the session; click "Switch (/cd)" to do that. The current conversation is put aside and comes back when you switch back.
- *Conversations (n)* lists what Claude Code and Antigravity CLI did in that folder; pick one to review and continue it. *+ New* starts another. Antigravity IDE conversations are not listed.
- Drop files or folders (from the app or File Explorer) on the panel to attach them, then say what to do. The agent works on the original files; nothing is copied.
- Enter sends, Shift+Enter adds a new line, ↑ / ↓ recall earlier prompts. Esc, Ctrl+C (with no text selected) or the Stop button stops the running turn.
- Settings › Agent: the CLI, the model (Default / Fast / Thorough, or an exact name sent as `--model`), the reasoning effort (`--effort`: low, medium, high, xhigh, max), the permission level at open, and whether a session starts with the app. Everything else stays in the CLI's own settings file, which the app never edits; free-form extra arguments are left out on purpose, because they could bypass the permission levels.

Choosing a CLI runs exactly that CLI, as if typed in a terminal: your settings, MCP servers and skills stay as they are. When Claude Code needs permission (run a command, look outside the working folder…), the panel shows "Allow …?" with three buttons: *Allow*, *Allow for this session* (no more asks for the same kind of action until the session closes; not written to Claude Code's settings) and *Deny*. Claude Code sessions in the panel have the PowerShell tool turned on (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`) so Windows commands run directly; if you have set that variable yourself, your value is kept.

**Project brain.** The nearest folder holding `.agents`, `.agent`, `_agents` or `_agent` is the project root, and that folder is its brain: rules and knowledge the agent follows first. The panel asks "Trust this folder?" the first time. The brain is read-only by default:

- Claude Code asks before every write to it and shows what will be written.
- Antigravity is blocked from writing; click the *Brain* line › *Allow writing for one turn* to lift that. At Full access its shell commands can still reach the brain and the app cannot block them; the confirmation says so.

Three permission levels (colored pill at the top of the panel, or `/quyen`) map to the CLI's permission modes:

- **Read only** (default): no file edits. Claude Code asks for anything else; Antigravity blocks it.
- **Edit files**: Claude Code runs in auto mode — safe actions (read, list, edit files, read-only commands) run on their own and only risky ones ask or are blocked. Needs Claude Code 2.1.336 or later; older versions edit files on their own but still ask before commands (the panel reminds you to update). Antigravity edits files on its own, outside the working folder too; commands are blocked.
- **Full access**: every tool including commands. The app runs the CLI with `--dangerously-skip-permissions`: it does everything without asking, even outside the current folder, and there is **no undo**. You must confirm each time you turn it on; it is never remembered (restarting the app returns to the default level).

Steps blocked for lack of permission (Antigravity, or editing at Read only) are shown on a yellow background with a link to change the level.

Local commands handled by the app:

| Command | Action |
|---|---|
| `/claude`, `/anti` (`/agy`) | switch CLI |
| `/moi` | new session |
| `/dung` | stop the running turn |
| `/quyen chi-doc \| sua-tep \| toan-quyen` | permission level (read only / edit files / full access) |
| `/model <name>` | change model (`/model mac-dinh` lets the CLI choose) |
| `/cd` | move the session to the folder you are viewing |
| `/xoa` | clear the screen |
| `/giup` | help |

Anything else starting with "/" is sent to the CLI as is.

> The CLI can read files in its working folder (according to the permission level) and sends what it reads to its own servers (Anthropic or Google) under your account. Do not open a session in a folder whose data must not leave your PC.
