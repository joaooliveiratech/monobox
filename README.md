# monobox

<p align="center">
  <a href="https://github.com/joaooliveiratech/monobox/releases/latest"><img src="https://img.shields.io/github/v/release/joaooliveiratech/monobox?color=7aa2f7&label=tag&logo=github&style=flat-square" alt="Latest Tag"></a>
  <a href="https://github.com/joaooliveiratech/monobox/releases/latest"><img src="https://img.shields.io/github/downloads/joaooliveiratech/monobox/total?color=9ece6a&label=downloads&logo=github&style=flat-square" alt="Total Downloads"></a>
  <a href="https://goreportcard.com/report/github.com/joaooliveiratech/monobox"><img src="https://goreportcard.com/badge/github.com/joaooliveiratech/monobox?style=flat-square" alt="Go Report Card"></a>
  <a href="https://github.com/joaooliveiratech/homebrew-tap"><img src="https://img.shields.io/badge/homebrew-v0.0.9-b8ff3d?logo=homebrew&style=flat-square" alt="Homebrew Version"></a>
</p>

<p align="center">
  <a href="https://github.com/joaooliveiratech/monobox"><strong>MonoBox v0.0.9 · joaooliveiratech/monobox</strong></a>
</p>

**Terminal UI for Docker and Podman containers.** A TUI tool that lists all your containers with live status, log streaming, and one-key lifecycle actions — with confirmation guards for every mutating command.

![MonoBox Demo](img/demo.gif)

Built with [Bubble Tea](https://github.com/charmbracelet/bubbletea), [Lip Gloss](https://github.com/charmbracelet/lipgloss), and [Bubbles](https://github.com/charmbracelet/bubbles).

---

## 📸 Screenshots

### Container Dashboard & Live Logs
Grouped Docker Compose stacks, service icons, live CPU/Memory stats, port URLs, and real-time log tailing:
![MonoBox Dashboard](img/dashboard.png)

### Environment Variables & Secret Masking
Inspect container environment variables (`E`) with automatic secret masking and `m` to toggle visibility:
![MonoBox Environment Variables](img/env.png)

### Container JSON Inspector
View full formatted container configuration, health probe logs, and network details (`i`):
![MonoBox Container Inspect](img/inspect.png)

### Table-Structured Shortcuts Reference
Searchable multi-column shortcuts reference (`?` / `Ctrl+P`):
![MonoBox Shortcuts Reference](img/shortcuts.png)

---

## Installation

### Option 1 — Homebrew (macOS & Linux)

```bash
brew tap joaooliveiratech/tap
brew install monobox
```

### Option 2 — Pre-built binary

Download the latest release for your platform from the [Releases page](https://github.com/joaooliveiratech/monobox/releases/latest).

### Option 3 — Install with `go install`

```bash
go install github.com/joaooliveiratech/monobox/cmd/monobox@latest
```

> Requires Go 1.25.0 or later.

### Option 4 — Build from source

```bash
git clone https://github.com/joaooliveiratech/monobox.git
cd monobox
go build -buildvcs=false -o monobox ./cmd/monobox
```

---

## Features

- **Auto-detect engine** — Docker first, then Podman; graceful offline fallback and auto-reconnect when daemon starts
- **Focused dashboard** — Neovim-like dense aesthetic, transparent selected rows with bold cyan pointer (`▶`), compact 2-line header, stable-width service icons, and contextual quick actions
- **Animated Startup Screen** — smooth brand wordmark, scanning indicator, and progress animation matching MonoGit
- **Precision mouse wheel scrolling** — strict 1-item / 1-line precision scroll with release filtering and debounce
- **Decoupled high-performance polling** — asynchronous container list and stats refreshes with instant UI response
- **Live log streaming** — real-time `docker logs -f` / `podman logs -f` with follow mode, log export (`s`), search match navigation (`n`/`N`), severity filtering (`!`), and Regex pattern search (`Ctrl+R`)
- **Lifecycle & Compose actions** — start/stop toggle, pause/unpause, restart, and batch Compose `up -d` (`u`) / `down` (`D`)
- **System Prune Modal (`P`)** — reclaim disk space by safely removing stopped containers, unused networks, and dangling/unused images
- **In-App Settings Editor (`S`)** — customize themes, refresh rates, log line & tail limits directly in the TUI
- **Clipboard Integration (`y` / `Y`)** — one-key copy of container IDs or full container metadata
- **Historical Metrics Graph (`M`)** — full-screen CPU & Memory timeline chart with min/max/current stats
- **Port Conflict Detection (`⚠️`)** — automatic detection and confirmation guard before starting containers with occupied host ports
- **Interactive Theme Menu (`T`)** — switch themes in real time (Tokyo Night, Dracula, Nord, Gruvbox, Monokai, One Dark)
- **User Config (`~/.config/monobox/config.yaml`)** — atomic writes with restrictive permissions (`0600` file, `0700` dir)
- **Container Inspection DX (`E` & `H`)** — interactive Environment Variables modal (`E`) with secret masking (`m`), Healthcheck probe logs modal (`H`), Mounts & Network details
- **Smart Shell Fallback (`e` / `x`)** — interactive shell execution with automatic `/bin/bash` → `/bin/sh` → `/bin/ash` fallback
- **Redis Keys Manager (`K`)** — explore keys in running Redis containers, filter keys (`/`), delete individual keys (`d`), and flush all keys (`X`) behind confirmation guards
- **Metrics & High-Load Alerts (`⚡` / `🔥`)** — visual warning badges when CPU/Memory usage exceeds 80% or 90%
- **Clean Port Mapping** — deduplicated host-to-container port mapping (e.g. `5115 ➔ 8080/tcp`) and host URL (`http://localhost:5115`)
- **Categorized Shortcuts (`?` / `Ctrl+P`)** — MonoGit-style multi-column shortcuts overlay with clean dividers and rounded borders
- **Security first** — discrete exec arguments, validated port numbers (1-65535), no shell injection, log file and config at `0600`

---

## Keybindings

### Global

| Key | Action |
|-----|--------|
| `↑` / `k`, `↓` / `j` | Navigate containers / scroll modal (1 item/line per notch) |
| `←` / `h`, `→` / `l` | Switch panel focus |
| `1`, `2` | Jump to Containers / Logs panel |
| `tab` | Toggle panel focus |
| `<` / `,`, `>` / `.` | Resize panel divider |
| `S` | In-app Settings Editor modal |
| `P` | System Prune modal |
| `T` | Interactive Theme Menu modal |
| `?` / `Ctrl+P` | Shortcuts Help Overlay modal (with live search filter) |
| `q` / `Ctrl+C` | Quit |

### Container List Panel

| Key | Action |
|-----|--------|
| `Enter` | Open live log stream |
| `Ctrl+D` | Half page down (5 items) |
| `Ctrl+U` | Half page up (5 items) |
| `g` / `Home` | Jump to first container |
| `G` / `End` | Jump to last container |
| `/` | Real-time container search & filter |
| `e` / `x` | Exec interactive shell (bash / sh / ash fallback) |
| `E` | View Environment Variables modal (`m` to toggle secret masking) |
| `H` | View Healthcheck Probe Logs modal |
| `i` | Inspect container details (`Tab` toggles Raw JSON, `y` copies) |
| `M` | Historical CPU & Memory metrics graph modal |
| `c` / `Ctrl+L` | Clear container logs (truncate engine logs or clear view only) |
| `s` | Start / stop toggle |
| `p` | Pause / unpause container |
| `r` | Restart container |
| `d` / `Delete` | Remove container (confirms with `y` / `n`) |
| `K` | Redis Keys Manager modal (`d` delete key, `X` flush all, `/` filter) |
| `y` | Copy Container ID to clipboard |
| `Y` | Copy Container info to clipboard |
| `o` | Open mapped host port in browser (`http://localhost:port`) |
| `u` *(on group)* | Compose Up (`docker compose up -d`) |
| `D` *(on group)* | Compose Down (`docker compose down`, confirms) |

### Log Panel

| Key | Action |
|-----|--------|
| `↑↓` / `jk` | Scroll logs |
| `PgUp` / `Ctrl+U` | Page up |
| `PgDn` / `Ctrl+D` | Page down |
| `g` / `Home` | Jump to top |
| `End` / `G` | Jump to bottom |
| `f` | Toggle follow mode |
| `t` | Toggle log timestamps |
| `!` | Cycle log severity filter (`ALL` → `INFO+` → `WARN+` → `ERROR`) |
| `/` | Search / filter logs |
| `n` / `N` | Next / previous search match |
| `Ctrl+R` | Toggle Regex pattern search |
| `s` / `Ctrl+S` | Export logs to `.log` file (`0600` permissions) |
| `c` / `Ctrl+L` | Clear logs (`y` truncate engine logs, `v` clear view only) |
| `Esc` | Back to container list |

---

## Icon Legend

| Icon | Service |
|------|---------|
| 🐘 | Postgres / PostgreSQL |
| ⚡ | Redis |
| 🍃 | MongoDB |
| 🐬 | MySQL / MariaDB |
| 🌐 | Nginx / Caddy / Web server |
| 🔧 | gRPC / API service |
| 🔐 | Auth service (OpenFGA, Keycloak) |
| ☁️ | Cloud / LocalStack / MinIO |
| 📬 | Message queue (RabbitMQ, Kafka) |
| 🦭 | Podman container |
| 🐳 | Docker container |

---

## Architecture

```
monobox/
├── cmd/monobox/          # Entry point
├── internal/
│   ├── domain/           # Core entities: Container, ContainerProvider interface
│   ├── adapters/
│   │   ├── engine/       # Docker & Podman providers (exec-based, no shell injection)
│   │   └── tui/          # Bubble Tea UI: model, update, view, keys, commands
│   └── pkg/
│       ├── ui/           # Shared Lip Gloss styles and theme system
│       └── logging/      # File-based slog logger (0600 permissions)
└── .goreleaser.yaml      # Multi-platform release config
```

**Security note:** Container commands use `exec.Command` with discrete arguments — zero shell injection vectors. Log files are created with `0600` permissions. The Docker Desktop log-clear helper runs in a read-only, capability-dropped container with `--network none`.

---

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

1. Fork the repository
2. Create a feature branch: `git checkout -b feat/my-feature`
3. Commit your changes following [Conventional Commits](https://www.conventionalcommits.org/)
4. Push and open a Pull Request

---

## Requirements

- Docker **or** Podman with daemon/service running

---

## License

[MIT](LICENSE) © João Oliveira
