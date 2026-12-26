# AGENTS.md

This file provides guidance to coding agents when working with code in this repository.

MonoBox is a container TUI for Docker and Podman written in Rust (Ratatui + Crossterm + Tokio): live container status, log streaming, and one-key lifecycle actions behind confirmation guards.

Read [`RULES.md`](./RULES.md) before making changes. When this repo sits inside the `~/dev` workspace, the parent `AGENTS.md` and `RULES.md` also apply.

## Commands

```bash
make build            # cargo build --release (opt-level=3, lto=true, strip=true)
make install-local    # clean uninstall + install to ~/.local/bin/monobox
make test             # cargo test
make lint             # cargo clippy --all-targets -- -D warnings
make fmt              # cargo fmt --all
make fmt-check        # cargo fmt --all -- --check
```

Runtime flags: `--version` / `-V` (and legacy `-version`).

## Architecture

MonoBox intentionally has no `usecase` layer — the TUI consumes `domain::ContainerProvider` directly, implemented by `src/adapters/engine`. Keep that shape rather than half-introducing a usecase layer.

- `src/domain/` — `mod.rs` and `inspect.rs` hold entities (`Container`, `ContainerStats`, `ContainerInspectDetails`, etc.) and the async `ContainerProvider` trait.
- `src/adapters/engine/` — `detect_engine()` picks Docker first, then Podman, and falls back gracefully offline; `CliProvider` executes discrete `tokio::process::Command` args for both Docker and Podman.
- `src/adapters/tui/` — `mod.rs` (async event loop + shell suspend/resume), `state.rs` (app state, tree nodes, filtering, port conflict detection, stats history), `update.rs` (event/key/mouse handlers & async command spawners), `view.rs` (dashboard, splash, header, panels, logs, footer), `view_modals.rs` (all modals and multi-column shortcuts overlay).
- `src/pkg/` — `ui/` (`theme.rs` with 6 themes, `sparkline.rs` for mini-bars & sparklines), `config.rs` (atomic `0600` YAML config), `logging.rs` (rotating `0600` file logger), `clipboard.rs` (`arboard`).

Container list and stats refresh on independent async tasks so the UI stays responsive; log follow (`docker logs -f` / `podman logs -f`) streams through an unbounded channel rather than blocking the render loop.

## Conventions

- All engine access goes through `src/adapters/engine` with discrete `Command` args, never a shell string.
- Every mutating command (remove, clear logs, prune, batch compose actions, Redis delete/flush) needs a confirmation modal.
- Keep `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --all -- --check` green.
