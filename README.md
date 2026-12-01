# lidctl

[![Release](https://img.shields.io/github/v/release/Erchoc/lidctl)](https://github.com/Erchoc/lidctl/releases/latest)
[![CI](https://github.com/Erchoc/lidctl/actions/workflows/ci.yml/badge.svg)](https://github.com/Erchoc/lidctl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: macOS](https://img.shields.io/badge/platform-macOS%20(arm64%20%7C%20x86__64)-lightgrey.svg)](https://github.com/Erchoc/lidctl/releases)

[English](README.md) | [简体中文](README_CN.md) | [llms.txt](llms.txt) | [Agent Skill](skills/lidctl/SKILL.md)

**Zero-dependency macOS CLI** (pure Rust standard library, single ~350 KB binary) for inspecting MacBook lid state, controlling clamshell sleep, and keeping your Mac awake on lid close while still allowing automatic display sleep and screen lock.

## Why `lidctl`?

- **Zero external dependencies**: No crates, no runtime dependencies — links only to `/usr/lib/libSystem.B.dylib`.
- **Inspect lid & power state**: Query `AppleClamshellState`, `SleepDisabled`, power source, battery level, `displaysleep`, and screen-lock delay in human-readable text or JSON.
- **Keep awake + auto-lock**: Disable system sleep on lid close (`pmset disablesleep 1`) while keeping `displaysleep` active, or run `lidctl watch` to lock and sleep the display the instant the lid closes.
- **Script & AI-Agent friendly**: Structured `--json` output, deterministic exit codes, and `--non-interactive` (`sudo -n`) mode that never hangs in headless / non-TTY environments.

## Installation

### Homebrew (Recommended)

```bash
brew install erchoc/tap/lidctl
```

### Agent Skill (for AI Coding Agents)

```bash
npx skills add Erchoc/lidctl
```

### Build from Source

```bash
git clone https://github.com/Erchoc/lidctl.git
cd lidctl
cargo build --release
cp target/release/lidctl /usr/local/bin/lidctl
```

## Quick Start

```bash
# Show full lid, sleep, power, display-sleep, and screen-lock status
lidctl
lidctl status --json

# Check lid state only (prints 'closed' or 'open'; exit 0 if closed, 1 if open)
lidctl state
if lidctl state -q; then echo "Lid is closed"; fi

# View or toggle clamshell sleep
lidctl sleep status
lidctl sleep status --json
lidctl sleep off                 # Keep awake when lid closes (all power modes)
lidctl sleep off --scope ac      # Keep awake on AC power only
lidctl sleep on                  # Restore normal sleep on lid close

# Keep awake on lid close + ensure display still auto-sleeps/locks
lidctl keep-awake --display-sleep 5
lidctl keep-awake -d 5 --scope ac --lock-now

# Watch lid events: immediately lock + turn off display when lid closes
lidctl watch
lidctl watch --interval 500 --on-close "echo closed"

# Lock screen immediately (optionally also turn off display)
lidctl lock
lidctl lock --display-sleep

# Restore normal sleep behavior (ALWAYS run before putting MacBook in a bag!)
lidctl restore
```

## Machine-Readable Output & Exit Codes (for Scripts & AI Agents)

### `lidctl status --json`

```json
{
  "lid_closed": false,
  "lid_state": "open",
  "clamshell_causes_sleep": false,
  "sleep_disabled": false,
  "power_source": "AC Power",
  "battery_percent": 95,
  "display_sleep_minutes": {
    "current": 10,
    "ac": 10,
    "battery": 10
  },
  "screen_lock": "delay_900s"
}
```

### `lidctl state --json`

```json
{
  "closed": false,
  "state": "open",
  "causes_sleep": false
}
```

### `lidctl sleep status --json`

```json
{
  "sleep_disabled": false,
  "clamshell_sleep": "on"
}
```

### Exit Codes

| Command | Exit `0` | Exit `1` | Exit `2` |
| --- | --- | --- | --- |
| `lidctl state` | Lid is **closed** | Lid is **open** | Error |
| All other commands | Success | Unsupported OS (non-macOS) | Invalid arguments or command error |

### Non-Interactive Mode (Headless / Agent Environments)

Commands that modify power settings (`sleep on/off`, `keep-awake`, `restore`) require root privileges via `pmset`. To prevent hanging at a password prompt in scripts or AI agents, pass `--non-interactive` (`-n`) or set `LIDCTL_NON_INTERACTIVE=1`:

```bash
LIDCTL_NON_INTERACTIVE=1 lidctl keep-awake --display-sleep 5
```

If you want passwordless `pmset` for automation, you can optionally add a scoped `sudoers` rule (replace `<username>`):

```bash
sudo visudo -f /etc/sudoers.d/lidctl
# Add:
<username> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep *, /usr/bin/pmset -c disablesleep *, /usr/bin/pmset -b disablesleep *, /usr/bin/pmset -a displaysleep *, /usr/bin/pmset -c displaysleep *, /usr/bin/pmset -b displaysleep *
```

## How It Works

- **Lid state**: Parses `AppleClamshellState` and `AppleClamshellCausesSleep` from `/usr/sbin/ioreg -r -k AppleClamshellState -d 4`.
- **Clamshell & display sleep**: Reads/writes `/usr/bin/pmset` (`disablesleep`, `displaysleep`, `-g`, `-g custom`, `-g batt`).
- **Screen lock policy**: Reads `/usr/sbin/sysadminctl -screenLock status`.
- **Instant screen lock**: Dynamically loads `SACLockScreenImmediate` from macOS `login.framework` via `dlopen`/`dlsym` (no Accessibility permission required; falls back to `pmset displaysleepnow`).

## Thermal Safety Warning

> Always run `lidctl restore` before placing your MacBook into a backpack or sleeve. Running a MacBook closed in an enclosed space with `SleepDisabled = 1` can cause overheating and battery drain.

## License

[MIT](LICENSE)
