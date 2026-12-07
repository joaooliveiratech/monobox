package tui

import (
	"bufio"
	"context"
	"errors"
	"io"
	"os"
	"os/exec"
	"runtime"
	"strconv"
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/adapters/engine"
	"github.com/joaooliveiratech/monobox/internal/domain"
	"github.com/joaooliveiratech/monobox/internal/pkg/logging"
)

func (m Model) loadContainersCmd() tea.Cmd {
	p := m.provider
	eng := m.engine
	return func() tea.Msg {
		if p == nil {
			if detectedProvider, detectedEngine, err := engine.DetectEngine(); err == nil {
				return engineDetectedMsg{provider: detectedProvider, engine: detectedEngine}
			}
			return containersLoadedMsg{containers: []containerItem{}}
		}
		list, err := p.List()
		if err != nil {
			logging.Error("list containers", "engine", eng, "err", err)
			if detectedProvider, detectedEngine, detectErr := engine.DetectEngine(); detectErr == nil && detectedEngine != eng {
				return engineDetectedMsg{provider: detectedProvider, engine: detectedEngine}
			}
			return containersLoadedMsg{err: err}
		}
		items := make([]containerItem, len(list))
		for i, c := range list {
			items[i] = containerItem{Container: c}
		}
		return containersLoadedMsg{containers: items}
	}
}

func (m Model) loadStatsCmd() tea.Cmd {
	p := m.provider
	eng := m.engine
	return func() tea.Msg {
		if p == nil {
			return statsLoadedMsg{}
		}
		stats, err := p.Stats()
		if err != nil {
			logging.Error("load stats", "engine", eng, "err", err)
			return statsLoadedMsg{err: err}
		}
		return statsLoadedMsg{stats: stats}
	}
}

func (m Model) containerActionCmd(id, action string) tea.Cmd {
	p := m.provider
	return func() tea.Msg {
		if p == nil {
			return containerActionDoneMsg{id: id, action: action, err: errors.New("no container engine connected")}
		}
		var err error
		switch action {
		case "start":
			err = p.Start(id)
		case "stop":
			err = p.Stop(id)
		case "restart":
			err = p.Restart(id)
		case "pause":
			err = p.Pause(id)
		case "unpause":
			err = p.Unpause(id)
		case "remove":
			err = p.Remove(id, true)
		}
		return containerActionDoneMsg{id: id, action: action, err: err}
	}
}

func (m Model) batchActionCmd(projectName, action string, containerIDs []string) tea.Cmd {
	p := m.provider
	return func() tea.Msg {
		if p == nil {
			return batchActionDoneMsg{
				projectName: projectName,
				action:      action,
				count:       len(containerIDs),
				err:         errors.New("no container engine connected"),
			}
		}
		var lastErr error
		successCount := 0
		for _, id := range containerIDs {
			var err error
			switch action {
			case "start":
				err = p.Start(id)
			case "stop":
				err = p.Stop(id)
			case "restart":
				err = p.Restart(id)
			case "pause":
				err = p.Pause(id)
			case "unpause":
				err = p.Unpause(id)
			case "remove":
				err = p.Remove(id, true)
			}
			if err != nil {
				lastErr = err
			} else {
				successCount++
			}
		}
		return batchActionDoneMsg{
			projectName: projectName,
			action:      action,
			count:       len(containerIDs),
			success:     successCount,
			err:         lastErr,
		}
	}
}

func inspectCmd(p domain.ContainerProvider, containerID string, purpose inspectPurpose) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return inspectDoneMsg{containerID: containerID, purpose: purpose, err: errors.New("no container engine connected")}
		}
		content, err := p.Inspect(containerID)
		return inspectDoneMsg{containerID: containerID, content: content, purpose: purpose, err: err}
	}
}

func exportLogsCmd(filename string, lines []string) tea.Cmd {
	return func() tea.Msg {
		content := strings.Join(lines, "\n") + "\n"
		err := os.WriteFile(filename, []byte(content), 0600)
		return logsExportedMsg{filename: filename, lines: len(lines), err: err}
	}
}

func openBrowserCmd(port string) tea.Cmd {
	return func() tea.Msg {
		portNum, err := strconv.Atoi(port)
		if err != nil || portNum < 1 || portNum > 65535 {
			logging.Error("invalid port for browser", "port", port)
			return nil
		}
		url := "http://localhost:" + strconv.Itoa(portNum)
		var cmd *exec.Cmd
		switch runtime.GOOS {
		case "darwin":
			cmd = exec.Command("open", url)
		case "windows":
			cmd = exec.Command("rundll32", "url.dll,FileProtocolHandler", url)
		default:
			cmd = exec.Command("xdg-open", url)
		}
		_ = cmd.Run()
		return nil
	}
}

func clearContainerLogsCmd(p domain.ContainerProvider, containerID string) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return containerLogsClearedMsg{containerID: containerID, err: errors.New("no container engine connected")}
		}
		err := p.ClearLogs(containerID)
		return containerLogsClearedMsg{containerID: containerID, err: err}
	}
}

func openLogStreamTailCmd(p domain.ContainerProvider, containerID string, tail int, timestamps bool) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return logStreamDoneMsg{containerID: containerID}
		}
		ctx, cancel := context.WithCancel(context.Background())
		rc, err := p.Logs(ctx, containerID, tail, true, timestamps)
		if err != nil {
			cancel()
			logging.Error("open log stream", "container", containerID, "err", err)
			return logStreamDoneMsg{containerID: containerID}
		}
		return logStreamOpenedMsg{
			containerID: containerID,
			reader:      rc,
			scanner:     newLogScanner(rc),
			ctx:         ctx,
			cancel:      cancel,
		}
	}
}

func nextLogLineCmd(ctx context.Context, containerID string, sc *bufio.Scanner) tea.Cmd {
	return func() tea.Msg {
		select {
		case <-ctx.Done():
			return logStreamDoneMsg{containerID: containerID}
		default:
		}
		if sc.Scan() {
			return logLineMsg{containerID: containerID, line: sc.Text()}
		}
		if err := sc.Err(); err != nil {
			logging.Error("scanner error", "container", containerID, "err", err)
		}
		return logStreamDoneMsg{containerID: containerID}
	}
}

func newLogScanner(r io.Reader) *bufio.Scanner {
	sc := bufio.NewScanner(r)
	buf := make([]byte, 1024*1024)
	sc.Buffer(buf, 1024*1024)
	return sc
}

func splashTickCmd() tea.Cmd {
	return tea.Tick(splashTickInterval, func(time.Time) tea.Msg {
		return splashTickMsg{}
	})
}

func (m Model) tickCmd() tea.Cmd {
	interval := m.refreshInterval
	if interval <= 0 {
		interval = refreshInterval
	}
	return tea.Tick(interval, func(t time.Time) tea.Msg {
		return tickMsg(t)
	})
}

func clearStatusCmd(id int) tea.Cmd {
	return tea.Tick(statusClearDuration, func(time.Time) tea.Msg {
		return clearStatusMsg{id: id}
	})
}

func pruneCmd(p domain.ContainerProvider, all bool) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return pruneDoneMsg{err: errors.New("no container engine connected")}
		}
		out, err := p.SystemPrune(all)
		return pruneDoneMsg{output: out, err: err}
	}
}

func composeCmd(p domain.ContainerProvider, project, action string) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return composeActionDoneMsg{project: project, action: action, err: errors.New("no container engine connected")}
		}
		var err error
		if action == "up" {
			err = p.ComposeUp(project)
		} else {
			err = p.ComposeDown(project)
		}
		return composeActionDoneMsg{project: project, action: action, err: err}
	}
}

func loadRedisKeysCmd(p domain.ContainerProvider, containerID string) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return redisKeysLoadedMsg{containerID: containerID, err: errors.New("no container engine connected")}
		}
		keys, err := p.RedisKeys(containerID)
		return redisKeysLoadedMsg{containerID: containerID, keys: keys, err: err}
	}
}

func deleteRedisKeyCmd(p domain.ContainerProvider, containerID, key string) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return redisKeyDeletedMsg{containerID: containerID, key: key, err: errors.New("no container engine connected")}
		}
		err := p.RedisDeleteKey(containerID, key)
		return redisKeyDeletedMsg{containerID: containerID, key: key, err: err}
	}
}

func flushRedisDBCmd(p domain.ContainerProvider, containerID string) tea.Cmd {
	return func() tea.Msg {
		if p == nil {
			return redisFlushDoneMsg{containerID: containerID, err: errors.New("no container engine connected")}
		}
		err := p.RedisFlushDB(containerID)
		return redisFlushDoneMsg{containerID: containerID, err: err}
	}
}

