package tui

import (
	"bufio"
	"context"
	"io"
	"time"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

type containersLoadedMsg struct {
	containers []containerItem
	err        error
}

type statsLoadedMsg struct {
	stats map[string]domain.ContainerStats
	err   error
}

type containerActionDoneMsg struct {
	id     string
	action string
	err    error
}

type batchActionDoneMsg struct {
	projectName string
	action      string
	count       int
	success     int
	err         error
}

type containerLogsClearedMsg struct {
	containerID string
	err         error
}

type logStreamOpenedMsg struct {
	containerID string
	reader      io.Closer
	scanner     *bufio.Scanner
	ctx         context.Context
	cancel      context.CancelFunc
}

type logLineMsg struct {
	containerID string
	line        string
}

type logStreamDoneMsg struct {
	containerID string
}

type splashTickMsg struct{}

type execDoneMsg struct {
	err error
}

type inspectPurpose int

const (
	inspectPurposeModal inspectPurpose = iota
	inspectPurposeBackground
	inspectPurposeEnv
	inspectPurposeHealth
)

type inspectDoneMsg struct {
	containerID string
	content     string
	purpose     inspectPurpose
	err         error
}

type logsExportedMsg struct {
	filename string
	lines    int
	err      error
}

type clearStatusMsg struct{ id int }

type tickMsg time.Time

type actionRefreshMsg struct{}

type pruneDoneMsg struct {
	output string
	err    error
}

type composeActionDoneMsg struct {
	project string
	action  string
	err     error
}

type engineDetectedMsg struct {
	provider domain.ContainerProvider
	engine   string
}

type redisKeysLoadedMsg struct {
	containerID string
	keys        []string
	err         error
}

type redisKeyDeletedMsg struct {
	containerID string
	key         string
	err         error
}

type redisFlushDoneMsg struct {
	containerID string
	err         error
}
