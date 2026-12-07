package engine

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os/exec"
	"sort"
	"strings"
	"time"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

const (
	cmdTimeoutShort   = 10 * time.Second
	cmdTimeoutDefault = 30 * time.Second
	cmdTimeoutLong    = 120 * time.Second
	maxRedisKeys      = 10000
)

func validateArg(name, value string) error {
	if value == "" {
		return fmt.Errorf("empty %s", name)
	}
	if strings.HasPrefix(value, "-") {
		return fmt.Errorf("invalid %s: must not start with '-'", name)
	}
	for _, r := range value {
		if r == 0 || r == '\n' || r == '\r' {
			return fmt.Errorf("invalid %s: contains control character", name)
		}
	}
	return nil
}

func validateRedisKey(key string) error {
	if key == "" {
		return fmt.Errorf("empty redis key")
	}
	if strings.ContainsRune(key, 0) {
		return fmt.Errorf("invalid redis key: contains NUL byte")
	}
	return nil
}

func runCmd(binary string, args ...string) error {
	return runCmdTimeout(cmdTimeoutDefault, binary, args...)
}

func runCmdTimeout(timeout time.Duration, binary string, args ...string) error {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	out, err := exec.CommandContext(ctx, binary, args...).CombinedOutput()
	if err != nil {
		if ctx.Err() == context.DeadlineExceeded {
			return fmt.Errorf("%s %s: timed out after %s", binary, strings.Join(args, " "), timeout)
		}
		return fmt.Errorf("%s %s: %s", binary, strings.Join(args, " "), strings.TrimSpace(string(out)))
	}
	return nil
}

type CLIProvider struct {
	binary string
	engine domain.Engine
}

func (c *CLIProvider) EngineName() domain.Engine {
	return c.engine
}

func (c *CLIProvider) List() ([]domain.Container, error) {
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutShort)
	defer cancel()
	var stderr bytes.Buffer
	cmd := exec.CommandContext(
		ctx,
		c.binary, "ps", "-a",
		"--no-trunc",
		"--format", "{{json .}}",
	)
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if err != nil {
		if ctx.Err() == context.DeadlineExceeded {
			return nil, fmt.Errorf("%s ps: timed out", c.binary)
		}
		if errStr := strings.TrimSpace(stderr.String()); errStr != "" {
			return nil, fmt.Errorf("%s ps: %s", c.binary, errStr)
		}
		return nil, fmt.Errorf("%s ps: %w", c.binary, err)
	}
	return parseDockerJSON(out, c.engine)
}

func (c *CLIProvider) Stats() (map[string]domain.ContainerStats, error) {
	return engineStats(c.binary)
}

func (c *CLIProvider) Start(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	return runCmd(c.binary, "start", id)
}

func (c *CLIProvider) Stop(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	return runCmd(c.binary, "stop", id)
}

func (c *CLIProvider) Restart(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	return runCmd(c.binary, "restart", id)
}

func (c *CLIProvider) Pause(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	return runCmd(c.binary, "pause", id)
}

func (c *CLIProvider) Unpause(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	return runCmd(c.binary, "unpause", id)
}

func (c *CLIProvider) Remove(id string, force bool) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	if force {
		return runCmd(c.binary, "rm", "-f", id)
	}
	return runCmd(c.binary, "rm", id)
}

func (c *CLIProvider) Inspect(id string) (string, error) {
	if err := validateArg("container ID", id); err != nil {
		return "", err
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutDefault)
	defer cancel()
	var stderr bytes.Buffer
	cmd := exec.CommandContext(ctx, c.binary, "inspect", id)
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if err != nil {
		if ctx.Err() == context.DeadlineExceeded {
			return "", fmt.Errorf("%s inspect %s: timed out", c.binary, id)
		}
		if errStr := strings.TrimSpace(stderr.String()); errStr != "" {
			return "", fmt.Errorf("%s inspect %s: %s", c.binary, id, errStr)
		}
		return "", fmt.Errorf("%s inspect %s: %w", c.binary, id, err)
	}
	var pretty bytes.Buffer
	if jsonErr := json.Indent(&pretty, out, "", "  "); jsonErr == nil {
		return pretty.String(), nil
	}
	return string(out), nil
}

func (c *CLIProvider) ExecCmd(id string) *exec.Cmd {
	return exec.Command(c.binary, "exec", "-it", id, "sh", "-c", "[ -x /bin/bash ] && exec /bin/bash || ([ -x /bin/sh ] && exec /bin/sh || exec /bin/ash)")
}

func (c *CLIProvider) Logs(ctx context.Context, id string, tail int, follow bool, timestamps bool) (io.ReadCloser, error) {
	if err := validateArg("container ID", id); err != nil {
		return nil, err
	}
	return dockerLogs(ctx, c.binary, id, tail, follow, timestamps)
}

func (c *CLIProvider) SystemPrune(all bool) (string, error) {
	args := []string{"system", "prune", "-f"}
	if all {
		args = append(args, "--all")
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutLong)
	defer cancel()
	out, err := exec.CommandContext(ctx, c.binary, args...).CombinedOutput()
	if err != nil {
		return "", fmt.Errorf("%s system prune: %s (%w)", c.binary, strings.TrimSpace(string(out)), err)
	}
	return strings.TrimSpace(string(out)), nil
}

func (c *CLIProvider) ComposeUp(project string) error {
	if err := validateArg("compose project", project); err != nil {
		return err
	}
	return runCmdTimeout(cmdTimeoutLong, c.binary, "compose", "-p", project, "up", "-d")
}

func (c *CLIProvider) ComposeDown(project string) error {
	if err := validateArg("compose project", project); err != nil {
		return err
	}
	return runCmdTimeout(cmdTimeoutLong, c.binary, "compose", "-p", project, "down")
}

func parseRedisKeysOutput(raw string) []string {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return []string{}
	}
	lines := strings.Split(raw, "\n")
	keys := make([]string, 0, min(len(lines), maxRedisKeys))
	for _, line := range lines {
		trimmed := strings.TrimSpace(line)
		if trimmed != "" {
			keys = append(keys, trimmed)
			if len(keys) >= maxRedisKeys {
				break
			}
		}
	}
	sort.Strings(keys)
	return keys
}

func (c *CLIProvider) RedisKeys(id string) ([]string, error) {
	if err := validateArg("container ID", id); err != nil {
		return nil, err
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutDefault)
	defer cancel()
	cmd := exec.CommandContext(ctx, c.binary, "exec", id, "redis-cli", "--scan")
	out, err := cmd.CombinedOutput()
	if err != nil {
		ctx2, cancel2 := context.WithTimeout(context.Background(), cmdTimeoutDefault)
		defer cancel2()
		cmdKeys := exec.CommandContext(ctx2, c.binary, "exec", id, "redis-cli", "KEYS", "*")
		outKeys, errKeys := cmdKeys.CombinedOutput()
		if errKeys != nil {
			return nil, fmt.Errorf("%s redis-cli keys: %s", c.binary, strings.TrimSpace(string(out)))
		}
		out = outKeys
	}
	return parseRedisKeysOutput(string(out)), nil
}

func (c *CLIProvider) RedisDeleteKey(id string, key string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	if err := validateRedisKey(key); err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutDefault)
	defer cancel()
	out, err := exec.CommandContext(ctx, c.binary, "exec", id, "redis-cli", "DEL", key).CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s redis-cli DEL: %s", c.binary, strings.TrimSpace(string(out)))
	}
	return nil
}

func (c *CLIProvider) RedisFlushDB(id string) error {
	if err := validateArg("container ID", id); err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), cmdTimeoutDefault)
	defer cancel()
	out, err := exec.CommandContext(ctx, c.binary, "exec", id, "redis-cli", "FLUSHDB").CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s redis-cli FLUSHDB: %s", c.binary, strings.TrimSpace(string(out)))
	}
	return nil
}

