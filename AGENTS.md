# AGENTS.md

This file provides guidance to coding agents when working with code in this repository.

MonoBox is a container TUI for Docker and Podman: live container status, log streaming, and one-key lifecycle actions behind confirmation guards.

Read [`RULES.md`](./RULES.md) before making changes. When this repo sits inside the `~/dev` workspace, the parent `AGENTS.md` and `RULES.md` also apply.

## Commands

`RULES.md` prescribes `-buildvcs=false` (the same flag `monostack` sets via `GOFLAGS`), so VCS metadata is not stamped into the binary. The build also succeeds without it — use the flag to stay consistent, not because it is required.

```bash
go build -buildvcs=false -o monobox ./cmd/monobox
go install -buildvcs=false ./cmd/monobox
go test ./...
go test -race -count=1 ./...     # what CI runs
go vet ./...
go test ./internal/adapters/tui -run TestName    # single test
```

Runtime flags: `-version`.

## Architecture

Unlike the other Go TUIs in this workspace, **MonoBox has no `internal/usecase` layer** — the TUI consumes `domain.ContainerProvider` directly, implemented by `internal/adapters/engine`. Keep that shape rather than half-introducing a usecase layer for one feature.

- `internal/domain/` — `container.go` and `inspect.go` hold the entities and the ports: `ContainerLifecycleProvider`, `LogProvider`, `InspectProvider`, `SystemProvider`, `ComposeProvider`, composed into `ContainerProvider`.
- `internal/adapters/engine/` — `detect.go` picks Docker first, then Podman, and errors clearly if neither is present; `cli_provider.go` is the shared `exec.Command` shell-out; `docker.go` and `podman.go` hold the engine-specific bits.
- `internal/adapters/tui/` — `model.go`, `messages.go`, `commands.go`, `update.go`, `update_keys.go`, `keys.go`, `view.go`, `view_panels.go`.
- `internal/pkg/` — `ui/` (styles, themes, `sparkline.go` for the stats graphs), `config/`, `logging/`, `clipboard/`.

Container list and stats refresh on independent polling cycles so the UI stays responsive; log follow (`docker logs -f` / `podman logs -f`) streams through a command rather than blocking `Update`.

## Conventions

- All engine access goes through `internal/adapters/engine` with discrete `exec.Command` args, never a shell string.
- Every mutating command (stop, kill, restart, remove, prune) needs a confirmation modal.
- Bump the version in **both** `cmd/monobox/main.go` (`version`, goreleaser ldflags target) and `internal/adapters/tui/model.go` (`var Version`), plus the README tag and Homebrew badges.
- CI (`.github/workflows/ci.yml`) runs vet, `go test -race -count=1 ./...`, and build on every push and PR to `main`.
