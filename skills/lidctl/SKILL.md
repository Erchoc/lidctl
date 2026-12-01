---
name: lidctl
description: Inspect MacBook lid (clamshell) state, toggle lid-close sleep (pmset disablesleep), keep macOS awake when the lid is closed while keeping automatic display sleep/lock, or watch lid events to auto-lock on close. Use when the user asks about MacBook clamshell mode, keeping a Mac running with the lid closed, checking whether the lid is open or closed, or auto-locking on lid close.
---

# lidctl

Use `lidctl` to inspect and control MacBook lid/clamshell power behavior on macOS.

## Ensure Installed

```bash
command -v lidctl || brew install erchoc/tap/lidctl
```

## Read-Only Queries (Safe, No Root Required)

Prefer `--json` when parsing output programmatically:

```bash
# Full status: lid state, clamshell sleep, power source, display sleep, screen lock
lidctl status --json

# Lid state only (exit 0 = closed, 1 = open, 2 = error)
lidctl state --json
lidctl state -q

# Clamshell sleep toggle only
lidctl sleep status --json
```

## Changing Power Settings (Requires Root / `pmset`)

Always pass `--non-interactive` (or set `LIDCTL_NON_INTERACTIVE=1`) when running in a non-TTY / agent shell so `sudo -n` fails fast instead of hanging at a password prompt:

```bash
# Keep awake on lid close while ensuring display still auto-sleeps (e.g. 5 min)
lidctl keep-awake --display-sleep 5 --non-interactive

# Same, but only when plugged into AC power
lidctl keep-awake --display-sleep 5 --scope ac --non-interactive

# Toggle clamshell sleep directly
lidctl sleep off --non-interactive
lidctl sleep on --non-interactive

# Restore normal sleep behavior
lidctl restore --non-interactive
```

If `--non-interactive` fails because `sudo` needs a password, give the user the exact command to run in their terminal (or mention `/etc/sudoers.d/lidctl` for passwordless `pmset`).

## Auto-Lock on Lid Close

```bash
# Watch lid transitions and immediately lock + turn off display when closed
lidctl watch

# Lock immediately (ONLY run when the user explicitly asks to lock the screen)
lidctl lock --display-sleep
```

## Safety Rules

- Do **not** run `lidctl lock` unless explicitly requested by the user.
- When enabling keep-awake (`sleep off` or `keep-awake`), remind the user to run `lidctl restore` before placing the MacBook into a bag to prevent overheating.
