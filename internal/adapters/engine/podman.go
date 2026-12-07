package engine

import (
	"context"
	"fmt"
	"os/exec"
	"strings"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

type PodmanProvider struct {
	CLIProvider
}

func NewPodmanProvider() *PodmanProvider {
	return &PodmanProvider{
		CLIProvider: CLIProvider{
			binary: "podman",
			engine: domain.EnginePodman,
		},
	}
}

func (p *PodmanProvider) ClearLogs(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutDefault)
	defer cancel()
	out, err := exec.CommandContext(ctx, "podman", "inspect", "--format", "{{.HostConfig.LogConfig.Path}}", id).Output()
	if err != nil {
		return fmt.Errorf("inspect log path: %w", err)
	}
	logPath := strings.TrimSpace(string(out))
	if logPath == "" || logPath == "<no value>" {
		ctx2, cancel2 := context.WithTimeout(context.Background(), cmdTimeoutDefault)
		defer cancel2()
		out, err = exec.CommandContext(ctx2, "podman", "inspect", "--format", "{{.LogPath}}", id).Output()
		if err != nil {
			return fmt.Errorf("inspect log path: %w", err)
		}
		logPath = strings.TrimSpace(string(out))
	}
	if logPath == "" || logPath == "<no value>" {
		return fmt.Errorf("no local log path found for container %s", id)
	}
	return clearLogFile(logPath)
}
