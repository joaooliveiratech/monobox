<div align="center">

# MonoBox

**Docker & Podman container dashboard for your terminal.**

Inspect Compose stacks, live CPU/memory metrics, streaming logs, environment variables, health probes, and Redis keys — with one-key lifecycle actions and confirmation modals for every destructive command.

<p>
  <a href="https://github.com/joaooliveiratech/monobox/releases/latest"><img src="https://img.shields.io/github/v/release/joaooliveiratech/monobox?color=7aa2f7&label=version&logo=github&style=flat-square" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/rust-2024-orange?style=flat-square&logo=rust" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/telemetry-zero-success?style=flat-square" alt="Zero Telemetry" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square" alt="MIT License" /></a>
</p>

<img src="img/demo.gif" alt="Tour of MonoBox: container dashboard, live log streaming, container inspect, environment secret masking, metrics graphs, settings and shortcuts" width="760">

[Watch in full quality (MP4)](img/demo.mp4)

</div>

Built in **Rust** with [Ratatui](https://ratatui.rs/), [Crossterm](https://github.com/crossterm-rs/crossterm), and [Tokio](https://tokio.rs/).

## A look inside

| | |
|:---:|:---:|
| <img src="img/dashboard.png" alt="Container dashboard with Compose stacks, live CPU and memory stats, and recent logs"><br>**Dashboard**: Compose stacks, health badges, live CPU/Memory sparklines, port URLs & recent logs | <img src="img/logs.png" alt="Live container log stream with severity highlighting"><br>**Live Logs (`Enter`)**: real-time follow, severity highlighting, regex search (`Ctrl+R`) & export |
| <img src="img/inspect.png" alt="Structured container inspect modal with networks, mounts and health"><br>**Container Inspect (`i`)**: structured overview, networks, mounts, health & `Tab` toggle to Raw JSON | <img src="img/env.png" alt="Environment variables modal with automatic secret masking"><br>**Environment & Secrets (`E`)**: inspect variables with automatic secret masking (`m` to toggle) |
| <img src="img/metrics.png" alt="Historical CPU and memory utilization graph modal"><br>**Resource Metrics (`M`)**: live historical CPU & Memory utilization charts | <img src="img/settings.png" alt="Configuration modal with 8 curated dark themes and live color swatches"><br>**Settings (`S`)**: 8 curated dark themes with live swatches, polling interval & log limits |

<p align="center">
  <img src="img/shortcuts.png" alt="Grouped shortcuts reference modal with live search" width="680"><br>
  <strong>Shortcuts Reference (<code>?</code>)</strong>: grouped keybindings with live search and quick hints
</p>

The video and screenshots are rendered directly from the real Ratatui interface against a mock container workspace. Regenerate them anytime with `cargo run --example tour_capture && uv run --with pillow scripts/tour.py`.

---

## Features

- **Auto-Detect Engine**: Automatically detects Docker first, then Podman, with graceful offline fallback and auto-reconnect when the daemon starts.
- **Layered MonoGit Design System**: Cohesive dark surface hierarchy, 1-line status header and keycap footer, full-width selected row accent bars (`▎`), tabbed detail workspace, and floating modals over a dimmed backdrop.
- **Compose Stack Grouping**: Automatically groups Docker/Podman Compose containers into collapsible stacks with running counts and batch start/stop, restart, `up -d`, `down`, and remove actions.
- **Confirmation Safeguards**: Mandatory confirmation dialogs for every destructive or mutating action — remove container, clear engine logs, system prune, batch stack actions, port conflicts, and Redis delete/flush.
- **Live Log Streaming**: Real-time `docker logs -f` / `podman logs -f` with follow mode (`f`), ISO timestamps (`t`), severity filtering (`!`), instant & regex search (`/`, `Ctrl+R`, `n`/`N`), and `0600` log export (`s`).
- **Container Inspection DX**: Structured details & Raw JSON inspector (`i`), Environment Variables with automatic secret masking (`E`, toggle with `m`), and Healthcheck probe logs (`H`).
- **Resource Metrics & Alerts**: Live CPU/Memory mini-bars, sparklines, full-screen historical charts (`M`), and visual high-load / critical badges (`⚡` / `🔥`).
- **Port Conflict Detection**: Automatic detection and confirmation guard before starting containers with occupied host ports, plus one-key browser open (`o`).
- **Smart Shell Exec (`e` / `x`)**: Interactive container shell with automatic `/bin/bash` → `/bin/sh` → `/bin/ash` fallback.
- **Redis Keys Manager (`K`)**: Browse, filter (`/`), delete (`d`), and flush (`X`) keys in running Redis containers behind confirmation guards.
- **System Prune (`P`)**: Safely reclaim disk space from stopped containers, unused networks, and dangling/unused images.
- **8 Curated Dark Themes**: Tokyo Night, Catppuccin Mocha, Rose Pine, Dracula, Nord, Gruvbox, Monokai, and One Dark — switchable live via Settings (`S`) or Theme Picker (`T`) with color swatches.
- **Security First**: Discrete `tokio::process::Command` arguments with zero shell injection vectors, zero telemetry, and restrictive `0600` permissions on config (`~/.config/monobox/config.yaml`) and exported logs.

---

## Installation

### Option 1 — Build & Install from source (Make / Cargo)

```bash
git clone https://github.com/joaooliveiratech/monobox.git
cd monobox
make install-local
```

Or with Cargo directly:

```bash
cargo install --path .
```

> Requires Rust 2024 edition (`rustc 1.85+`) and Docker or Podman.

---

## Keybindings

### Global

| Key | Action |
|-----|--------|
| `↑ \| k`, `↓ \| j` | Navigate containers / scroll modal |
| `← \| h`, `→ \| l` | Switch panel focus / cycle settings |
| `1`, `2`, `tab` | Jump to Containers / Logs panel |
| `< \| ,`, `> \| .` | Resize panel divider |
| `S` | Open Settings modal (themes, intervals, log limits) |
| `T` | Open interactive Theme Picker (8 dark themes) |
| `P` | Open System Prune modal |
| `? \| ctrl+p` | Toggle Shortcuts Reference overlay (with live search) |
| `q \| ctrl+c` | Quit MonoBox |

### Container List Panel

| Key | Action |
|-----|--------|
| `enter` | Open live log stream (or toggle Compose stack) |
| `ctrl+d \| ctrl+u` | Half-page down / up |
| `g \| G` | Jump to first / last item |
| `/` | Real-time container search & filter |
| `s` | Start / stop toggle (or batch stack start/stop) |
| `p` | Pause / unpause container |
| `r` | Restart container (or batch stack restart) |
| `d \| delete` | Remove container (confirmation required) |
| `e \| x` | Exec interactive shell (`bash` / `sh` / `ash` fallback) |
| `i` | Inspect container details (`tab` toggles Raw JSON, `y` copies) |
| `E` | View Environment Variables (`m` toggles secret masking) |
| `H` | View Healthcheck Probe Logs |
| `M` | Historical CPU & Memory metrics graph |
| `K` | Redis Keys Manager (`/` filter, `d` delete, `X` flush) |
| `c \| ctrl+l` | Clear container logs (truncate engine logs or clear view) |
| `y \| Y` | Copy container ID / full container info to clipboard |
| `o` | Open mapped host port in browser (`http://localhost:port`) |
| `u` *(on stack)* | Compose Up (`docker compose up -d`) |
| `D` *(on stack)* | Compose Down (`docker compose down`, confirmation required) |

### Log Panel

| Key | Action |
|-----|--------|
| `↑↓ \| jk` | Scroll logs |
| `ctrl+u \| ctrl+d` | Page up / down |
| `g \| G` | Jump to top / bottom |
| `f` | Toggle follow mode |
| `t` | Toggle ISO timestamps |
| `!` | Cycle severity filter (`ALL` → `INFO+` → `WARN+` → `ERROR`) |
| `/` | Search / filter logs |
| `n \| N` | Next / previous search match |
| `ctrl+r` | Toggle Regex pattern search |
| `s \| ctrl+s` | Export logs to `.log` file (`0600` permissions) |
| `c \| ctrl+l` | Clear logs (`y` truncate engine logs, `v` clear view only) |
| `esc` | Back to container list |

---

## Architecture

```
monobox/
├── Cargo.toml
├── Makefile
├── examples/
│   └── tour_capture.rs     # Headless Ratatui frame dumper for docs media
├── scripts/
│   └── tour.py             # Generates img/demo.mp4, img/demo.gif & PNG stills
├── src/
│   ├── main.rs             # CLI entry point & runtime flags
│   ├── lib.rs              # Library root
│   ├── domain/             # Core entities: Container, ContainerProvider trait, inspect parser
│   ├── adapters/
│   │   ├── engine/         # Docker & Podman providers (tokio::process::Command, discrete args)
│   │   └── tui/            # Ratatui + Crossterm UI: event loop, state, update, views, modals
│   └── pkg/
│       ├── ui/             # 8 dark themes with layered surface tokens & sparklines
│       ├── config.rs       # Atomic YAML config (~/.config/monobox/config.yaml, 0600)
│       ├── clipboard.rs    # Native OS clipboard via arboard
│       └── logging.rs      # Rotating file logger (0600 permissions)
└── tests/                  # Integration tests & Ratatui TestBackend rendering checks
```

**Security note:** Container commands use `tokio::process::Command` with discrete arguments — zero shell injection vectors. Log files and config files are created with `0600` permissions, and no telemetry is collected.

---

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

1. Fork the repository
2. Create a feature branch: `git checkout -b feat/my-feature`
3. Commit your changes following [Conventional Commits](https://www.conventionalcommits.org/)
4. Push and open a Pull Request

---

## License

[MIT](LICENSE) © João Oliveira
