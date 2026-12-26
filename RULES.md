# Monobox Rules

## Project-specific
- All container engine operations must go through `src/adapters/engine/` using `tokio::process::Command` with discrete arguments (never a shell string for engine commands).
- The TUI lives in `src/adapters/tui/` (Ratatui + Crossterm + Tokio; never block the TUI thread on IO).
- Shared UI themes and sparklines live in `src/pkg/ui/`.
- Every mutating action (stop, restart, remove, clear logs, prune, compose down, Redis delete/flush) must remain behind confirmation guards where applicable.
- Build: `make build` (`cargo build --release` with LTO + strip).
- Install locally: `make install-local` (clean uninstall of previous copies + install to `~/.local/bin/monobox`).
- Verify: `make test && make lint && make fmt-check`.
