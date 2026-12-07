package tui

import (
	"fmt"
	"strings"
	"time"

	"github.com/charmbracelet/bubbles/viewport"
	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/domain"
	"github.com/joaooliveiratech/monobox/internal/pkg/ui"
)

func (m *Model) Update(msg tea.Msg) (tea.Model, tea.Cmd) {
	oldStatus := m.statusMsg
	var cmd tea.Cmd

	switch msg := msg.(type) {
	case tea.WindowSizeMsg:
		cmd = m.handleResize(msg)
	case splashTickMsg:
		if m.showSplash {
			m.splashFrame++
			m.maybeHideSplash()
			if m.showSplash {
				cmd = splashTickCmd()
			}
		}
	case tickMsg:
		cmd = tea.Batch(m.loadContainersCmd(), m.loadStatsCmd())
	case actionRefreshMsg:
		cmd = tea.Batch(m.loadContainersCmd(), m.loadStatsCmd())
	case engineDetectedMsg:
		m.provider = msg.provider
		m.engine = msg.engine
		m.setStatus("✓ Connected to " + msg.engine)
		cmd = tea.Batch(m.loadContainersCmd(), m.loadStatsCmd())
	case statsLoadedMsg:
		cmd = m.handleStatsLoaded(msg)
	case containersLoadedMsg:
		cmd = m.handleContainersLoaded(msg)
	case containerActionDoneMsg:
		cmd = m.handleActionDone(msg)
	case batchActionDoneMsg:
		cmd = m.handleBatchActionDone(msg)
	case containerLogsClearedMsg:
		cmd = m.handleContainerLogsCleared(msg)
	case pruneDoneMsg:
		cmd = m.handlePruneDone(msg)
	case composeActionDoneMsg:
		cmd = m.handleComposeActionDone(msg)
	case inspectDoneMsg:
		cmd = m.handleInspectDone(msg)
	case logsExportedMsg:
		if msg.err != nil {
			m.setStatus(fmt.Sprintf("✗ Failed to export logs: %v", msg.err))
		} else {
			m.setStatus(fmt.Sprintf("✓ Saved %d log lines to %s", msg.lines, msg.filename))
		}
	case execDoneMsg:
		cmd = m.handleExecDone(msg)
	case redisKeysLoadedMsg:
		cmd = m.handleRedisKeysLoaded(msg)
	case redisKeyDeletedMsg:
		cmd = m.handleRedisKeyDeleted(msg)
	case redisFlushDoneMsg:
		cmd = m.handleRedisFlushDone(msg)
	case logStreamOpenedMsg:
		cmd = m.handleLogStreamOpened(msg)
	case logLineMsg:
		cmd = m.handleLogLine(msg)
	case logStreamDoneMsg:
		m.handleLogStreamDone(msg)
	case clearStatusMsg:
		if m.statusMsgID == msg.id {
			m.statusMsg = ""
		}
	case tea.KeyMsg:
		if m.showSplash && m.splashReady {
			m.showSplash = false
			return m, nil
		}
		cmd = m.handleKeys(msg)
	case tea.MouseMsg:
		cmd = m.handleMouse(msg)
	}

	if m.statusMsg != "" && m.statusMsg != oldStatus {
		m.statusMsgID++
		cmd = tea.Batch(cmd, clearStatusCmd(m.statusMsgID))
	}

	return m, cmd
}

func (m *Model) handleResize(msg tea.WindowSizeMsg) tea.Cmd {
	m.width = msg.Width
	m.height = msg.Height

	lpW := m.leftPanelWidth()
	rpW := m.rightPanelWidth()
	headerHeight := 2
	footerHeight := 1
	bodyHeight := m.height - headerHeight - footerHeight
	if bodyHeight < 5 {
		bodyHeight = 5
	}

	listInnerW := lpW - 2
	if listInnerW < 0 {
		listInnerW = 0
	}
	logsInnerW := rpW - 2
	if logsInnerW < 0 {
		logsInnerW = 0
	}

	innerHeight := bodyHeight - 2
	if innerHeight < 0 {
		innerHeight = 0
	}

	if m.listViewport.Width == 0 {
		m.listViewport = viewport.New(listInnerW, innerHeight)
	} else {
		m.listViewport.Width = listInnerW
		m.listViewport.Height = innerHeight
	}
	if m.logViewport.Width == 0 {
		m.logViewport = viewport.New(logsInnerW, innerHeight)
	} else {
		m.logViewport.Width = logsInnerW
		m.logViewport.Height = innerHeight
	}

	w := m.width - 8
	if w < 20 {
		w = 20
	}
	h := m.height - 8
	if h < 5 {
		h = 5
	}
	m.inspectViewport.Width = w
	m.inspectViewport.Height = h

	m.refreshListViewport()
	m.refreshLogViewportContent()
	return nil
}

func (m *Model) handleInspectDone(msg inspectDoneMsg) tea.Cmd {
	if m.inspectFetching != nil {
		delete(m.inspectFetching, msg.containerID)
	}
	if msg.err != nil {
		if msg.purpose != inspectPurposeBackground {
			m.setStatus(fmt.Sprintf("✗ Inspect failed: %s", msg.err))
		}
		return nil
	}
	if details, err := domain.ParseInspectDetails(msg.content); err == nil {
		if m.inspectDetailsCache == nil {
			m.inspectDetailsCache = make(map[string]*domain.ContainerInspectDetails)
		}
		m.inspectDetailsCache[msg.containerID] = details
	}
	if msg.purpose != inspectPurposeModal {
		return nil
	}
	m.showInspect = true
	m.inspectRawMode = false
	m.inspectContent = msg.content
	w := m.width - 8
	if w < 20 {
		w = 20
	}
	h := m.height - 8
	if h < 5 {
		h = 5
	}
	m.inspectViewport = viewport.New(w, h)
	m.refreshInspectViewportContent()
	return nil
}

func (m *Model) maybeFetchInspectDetails(containerID string) tea.Cmd {
	if m.provider == nil || containerID == "" {
		return nil
	}
	if m.inspectDetailsCache != nil && m.inspectDetailsCache[containerID] != nil {
		return nil
	}
	if m.inspectFetching == nil {
		m.inspectFetching = make(map[string]bool)
	}
	if m.inspectFetching[containerID] {
		return nil
	}
	m.inspectFetching[containerID] = true
	return inspectCmd(m.provider, containerID, inspectPurposeBackground)
}

func (m *Model) refreshAfterActionCmd() tea.Cmd {
	return tea.Batch(
		m.loadContainersCmd(),
		m.loadStatsCmd(),
		tea.Tick(800*time.Millisecond, func(time.Time) tea.Msg {
			return actionRefreshMsg{}
		}),
	)
}

func (m *Model) handleExecDone(msg execDoneMsg) tea.Cmd {
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Shell exited: %s", msg.err))
	} else {
		m.setStatus("✓ Shell session closed")
	}
	return tea.Batch(m.loadContainersCmd(), m.loadStatsCmd())
}

func (m *Model) handleStatsLoaded(msg statsLoadedMsg) tea.Cmd {
	if msg.err != nil {
		return nil
	}
	m.ApplyStats(msg.stats)
	m.refreshListViewport()
	return nil
}

func (m *Model) handleContainersLoaded(msg containersLoadedMsg) tea.Cmd {
	m.loading = false
	m.splashReady = true
	m.maybeHideSplash()

	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Error loading containers: %s", msg.err))
		return m.tickCmd()
	}

	if strings.HasPrefix(m.statusMsg, "✗ Error loading containers:") {
		m.statusMsg = ""
	}

	keepSplash := m.showSplash
	m.ApplyContainersLoaded(func() []domain.Container {
		list := make([]domain.Container, len(msg.containers))
		for i, item := range msg.containers {
			list[i] = item.Container
		}
		return list
	}())
	if keepSplash {
		m.showSplash = true
	}

	m.refreshListViewport()
	var cmds []tea.Cmd
	cmds = append(cmds, m.tickCmd())
	if c := m.selectedContainer(); c != nil {
		if m.stream == nil {
			cmds = append(cmds, m.startLogStream(c.ID))
		}
		if fetchCmd := m.maybeFetchInspectDetails(c.ID); fetchCmd != nil {
			cmds = append(cmds, fetchCmd)
		}
	}
	return tea.Batch(cmds...)
}

func (m *Model) handleActionDone(msg containerActionDoneMsg) tea.Cmd {
	if m.inspectDetailsCache != nil {
		delete(m.inspectDetailsCache, msg.id)
	}
	for i, c := range m.containers {
		if c.ID == msg.id {
			m.containers[i].loading = false
			m.containers[i].starting = false
			if msg.err == nil {
				switch msg.action {
				case "stop":
					m.containers[i].Status = domain.StatusExited
					m.containers[i].RunningFor = ""
				case "start", "restart":
					m.containers[i].Status = domain.StatusRunning
				}
			}
			break
		}
	}
	m.refreshListViewport()
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ %s failed: %s", msg.action, msg.err))
	} else {
		m.setStatus(fmt.Sprintf("✓ %s %s", msg.action, shortID(msg.id)))
	}
	return m.refreshAfterActionCmd()
}

func (m *Model) handleBatchActionDone(msg batchActionDoneMsg) tea.Cmd {
	for i, c := range m.containers {
		if c.ComposeProject == msg.projectName {
			m.containers[i].loading = false
			if m.inspectDetailsCache != nil {
				delete(m.inspectDetailsCache, c.ID)
			}
		}
	}
	m.refreshListViewport()

	if msg.err != nil && msg.success == 0 {
		m.setStatus(fmt.Sprintf("✗ batch %s failed for %s: %s", msg.action, msg.projectName, msg.err))
	} else if msg.err != nil {
		m.setStatus(fmt.Sprintf("⚠ batch %s for %s (%d/%d succeeded): %s", msg.action, msg.projectName, msg.success, msg.count, msg.err))
	} else {
		m.setStatus(fmt.Sprintf("✓ batch %s completed for %s (%d containers)", msg.action, msg.projectName, msg.count))
	}

	return m.refreshAfterActionCmd()
}

func (m *Model) handleContainerLogsCleared(msg containerLogsClearedMsg) tea.Cmd {
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Engine clear failed: %s (press c → v to clear view)", msg.err))
	} else {
		m.logLines = nil
		if m.logClearedView != nil {
			delete(m.logClearedView, msg.containerID)
		}
		m.refreshLogViewportContent()
		m.setStatus(fmt.Sprintf("✓ %s logs cleared", m.engine))
	}
	c := m.selectedContainer()
	if c != nil && c.ID == msg.containerID {
		return m.startLogStream(c.ID)
	}
	return nil
}

func (m *Model) handleLogStreamOpened(msg logStreamOpenedMsg) tea.Cmd {
	if msg.containerID != m.logContainerID {
		msg.cancel()
		_ = msg.reader.Close()
		return nil
	}
	m.cancelStream()
	m.stream = &logStream{
		containerID: msg.containerID,
		reader:      msg.reader,
		scanner:     msg.scanner,
		ctx:         msg.ctx,
		cancel:      msg.cancel,
	}
	m.refreshLogViewportContent()
	if m.logFollow {
		m.logViewport.GotoBottom()
	}
	return nextLogLineCmd(m.stream.ctx, msg.containerID, m.stream.scanner)
}

func (m *Model) handleLogLine(msg logLineMsg) tea.Cmd {
	if m.stream == nil || m.stream.containerID != msg.containerID {
		return nil
	}
	m.appendLogLine(msg.line)
	m.refreshLogViewportContent()
	return nextLogLineCmd(m.stream.ctx, msg.containerID, m.stream.scanner)
}

func (m *Model) handleLogStreamDone(msg logStreamDoneMsg) {
	if m.stream != nil && m.stream.containerID == msg.containerID {
		_ = m.stream.reader.Close()
		m.stream = nil
	}
}

func (m *Model) handlePruneDone(msg pruneDoneMsg) tea.Cmd {
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Prune failed: %s", msg.err))
	} else {
		m.setStatus("✓ System prune complete")
	}
	return tea.Batch(m.loadContainersCmd(), m.loadStatsCmd())
}

func (m *Model) handleComposeActionDone(msg composeActionDoneMsg) tea.Cmd {
	for i, c := range m.containers {
		if c.ComposeProject == msg.project {
			m.containers[i].loading = false
			if m.inspectDetailsCache != nil {
				delete(m.inspectDetailsCache, c.ID)
			}
		}
	}
	m.refreshListViewport()
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Compose %s for %s failed: %s", msg.action, msg.project, msg.err))
	} else {
		m.setStatus(fmt.Sprintf("✓ Compose %s %s", msg.action, msg.project))
	}
	return m.refreshAfterActionCmd()
}

func (m *Model) handleRedisKeysLoaded(msg redisKeysLoadedMsg) tea.Cmd {
	m.redisLoading = false
	if msg.err != nil {
		m.redisError = msg.err.Error()
		m.setStatus(fmt.Sprintf("✗ Redis keys error: %s", msg.err))
		return nil
	}
	m.redisError = ""
	m.redisKeys = msg.keys
	filtered := m.filteredRedisKeys()
	if m.redisCursor >= len(filtered) {
		m.redisCursor = max(0, len(filtered)-1)
	}
	m.setStatus(fmt.Sprintf("✓ Loaded %d Redis keys", len(msg.keys)))
	return nil
}

func (m *Model) handleRedisKeyDeleted(msg redisKeyDeletedMsg) tea.Cmd {
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Failed to delete Redis key: %s", msg.err))
		m.redisLoading = false
		return nil
	}
	m.setStatus(fmt.Sprintf("✓ Deleted Redis key %s", msg.key))
	m.redisLoading = true
	return loadRedisKeysCmd(m.provider, msg.containerID)
}

func (m *Model) handleRedisFlushDone(msg redisFlushDoneMsg) tea.Cmd {
	if msg.err != nil {
		m.setStatus(fmt.Sprintf("✗ Failed to flush Redis: %s", msg.err))
		m.redisLoading = false
		return nil
	}
	m.setStatus("✓ Flushed all Redis keys (FLUSHDB)")
	m.redisLoading = true
	return loadRedisKeysCmd(m.provider, msg.containerID)
}

func scrollViewport(vp *viewport.Model, delta int) {
	if delta < 0 {
		vp.LineUp(1)
	} else {
		vp.LineDown(1)
	}
}

func (m *Model) handleMouse(msg tea.MouseMsg) tea.Cmd {
	if m.showSplash {
		return nil
	}

	if msg.Action == tea.MouseActionRelease {
		return nil
	}

	if msg.Button == tea.MouseButtonWheelUp || msg.Button == tea.MouseButtonWheelDown {
		now := time.Now()
		if now.Sub(m.lastWheelTime) < wheelDebounce {
			return nil
		}
		m.lastWheelTime = now

		delta := 1
		if msg.Button == tea.MouseButtonWheelUp {
			delta = -1
		}

		if m.showHelp {
			scrollViewport(&m.helpViewport, delta)
			return nil
		}
		if m.showInspect {
			scrollViewport(&m.inspectViewport, delta)
			return nil
		}
		if m.showEnvModal {
			scrollViewport(&m.envViewport, delta)
			return nil
		}
		if m.showHealthModal {
			scrollViewport(&m.healthViewport, delta)
			return nil
		}
		if m.showGraphModal {
			scrollViewport(&m.graphViewport, delta)
			return nil
		}

		if m.showThemeMenu {
			if delta < 0 && m.themeCursor > 0 {
				m.themeCursor--
			} else if delta > 0 && m.themeCursor < len(ui.Themes)-1 {
				m.themeCursor++
			}
			ui.ApplyTheme(ui.Themes[m.themeCursor].Name)
			m.refreshListViewport()
			m.refreshLogViewportContent()
			return nil
		}

		if m.showSettingsModal {
			if m.settingsEditing {
				return nil
			}
			if delta < 0 && m.settingsCursor > 0 {
				m.settingsCursor--
			} else if delta > 0 && m.settingsCursor < 4 {
				m.settingsCursor++
			}
			return nil
		}

		if m.confirmRedisDelete || m.confirmRedisFlush {
			return nil
		}

		if m.showRedisModal {
			if m.redisFiltering {
				return nil
			}
			filteredKeys := m.filteredRedisKeys()
			if len(filteredKeys) > 0 {
				if delta < 0 && m.redisCursor > 0 {
					m.redisCursor--
				} else if delta > 0 && m.redisCursor < len(filteredKeys)-1 {
					m.redisCursor++
				}
			}
			return nil
		}

		if m.showPruneModal || m.confirmClearLogs || m.confirmRemove || m.confirmBatchAction != "" || m.confirmPortConflict || m.filtering || m.logSearching {
			return nil
		}

		// Mouse positioned over Panel 1 (Containers list)
		if msg.X < m.leftPanelWidth() {
			if m.activePanel != ListPanel {
				m.activePanel = ListPanel
				m.refreshListViewport()
			}
			nodes := m.VisibleTreeNodes()
			if len(nodes) == 0 {
				return nil
			}
			newCursor := max(0, min(len(nodes)-1, m.cursor+delta))
			if newCursor != m.cursor {
				m.cursor = newCursor
				m.refreshListViewport()
				return m.selectAndStreamContainerLogs()
			}
			return nil
		}

		// Mouse positioned over right panel (Logs / Details)
		m.activePanel = LogsPanel
		m.logFollow = false
		scrollViewport(&m.logViewport, delta)
		return nil
	}

	if msg.Action == tea.MouseActionPress && msg.Button == tea.MouseButtonLeft {
		if m.showHelp || m.showInspect || m.showEnvModal || m.showHealthModal || m.showGraphModal ||
			m.showThemeMenu || m.showSettingsModal || m.showPruneModal || m.showRedisModal ||
			m.confirmClearLogs || m.confirmRemove || m.confirmBatchAction != "" || m.confirmPortConflict ||
			m.confirmRedisDelete || m.confirmRedisFlush {
			return nil
		}
		if msg.X < m.leftPanelWidth() {
			if m.activePanel != ListPanel {
				m.activePanel = ListPanel
				m.refreshListViewport()
			}
		} else {
			if m.activePanel != LogsPanel {
				m.activePanel = LogsPanel
				m.logFollow = true
				m.logViewport.GotoBottom()
				c := m.selectedContainer()
				if c != nil && m.stream == nil {
					return m.selectAndStreamContainerLogs()
				}
			}
		}
	}

	return nil
}

