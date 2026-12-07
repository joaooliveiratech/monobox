package tui

import (
	"fmt"
	"os"
	"strconv"
	"strings"
	"time"
	"unicode"

	"github.com/charmbracelet/bubbles/textinput"
	"github.com/charmbracelet/bubbles/viewport"
	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/domain"
	"github.com/joaooliveiratech/monobox/internal/pkg/clipboard"
	"github.com/joaooliveiratech/monobox/internal/pkg/config"
	"github.com/joaooliveiratech/monobox/internal/pkg/ui"
)

func (m *Model) handleKeys(msg tea.KeyMsg) tea.Cmd {
	if m.confirmRedisDelete || m.confirmRedisFlush || m.showRedisModal {
		return m.handleRedisModalKeys(msg)
	}

	if m.showHelp {
		return m.handleHelpKeys(msg)
	}

	if m.showThemeMenu {
		return m.handleThemeMenuKeys(msg)
	}

	if m.showSettingsModal {
		return m.handleSettingsModalKeys(msg)
	}

	if m.showPruneModal {
		return m.handlePruneModalKeys(msg)
	}

	if m.showGraphModal {
		return m.handleGraphModalKeys(msg)
	}

	if m.showEnvModal {
		return m.handleEnvModalKeys(msg)
	}

	if m.showHealthModal {
		return m.handleHealthModalKeys(msg)
	}

	if m.showInspect {
		return m.handleInspectKeys(msg)
	}

	if m.confirmPortConflict {
		return m.handlePortConflictConfirmation(msg)
	}

	if m.confirmClearLogs {
		return m.handleClearLogsConfirmation(msg)
	}

	if m.confirmRemove {
		return m.handleRemoveConfirmation(msg)
	}

	if m.confirmBatchAction != "" {
		return m.handleBatchConfirmation(msg)
	}

	if m.filtering {
		return m.handleFilterKeys(msg)
	}

	if m.logSearching {
		return m.handleLogSearchKeys(msg)
	}

	if matchesKey(msg, keys.Quit...) {
		m.quitting = true
		m.cancelStream()
		return tea.Quit
	}

	if matchesKey(msg, keys.Help...) {
		m.showHelp = true
		m.helpSearchInput.Reset()
		m.helpViewport.GotoTop()
		return m.helpSearchInput.Focus()
	}

	if matchesKey(msg, keys.EnvModal...) {
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.showEnvModal = true
		m.envViewport.GotoTop()
		if m.inspectDetailsCache == nil || m.inspectDetailsCache[c.ID] == nil {
			return inspectCmd(m.provider, c.ID, inspectPurposeEnv)
		}
		return nil
	}

	if matchesKey(msg, keys.HealthModal...) {
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.showHealthModal = true
		m.healthViewport.GotoTop()
		if m.inspectDetailsCache == nil || m.inspectDetailsCache[c.ID] == nil {
			return inspectCmd(m.provider, c.ID, inspectPurposeHealth)
		}
		return nil
	}

	if matchesKey(msg, keys.ThemeMenu...) {
		m.openThemeMenu()
		return nil
	}

	if matchesKey(msg, keys.Panel1...) {
		if m.activePanel == ListPanel && (msg.String() == "left" || msg.String() == "h") {
			if node := m.selectedNode(); node != nil && node.Type == NodeProjectHeader && node.Expanded {
				m.toggleProjectExpanded(node.ProjectName)
				m.refreshListViewport()
				return nil
			}
		}
		m.activePanel = ListPanel
		m.refreshListViewport()
		return nil
	}

	if matchesKey(msg, keys.Panel2...) {
		if m.activePanel == ListPanel && (msg.String() == "right" || msg.String() == "l") {
			if node := m.selectedNode(); node != nil && node.Type == NodeProjectHeader && !node.Expanded {
				m.toggleProjectExpanded(node.ProjectName)
				m.refreshListViewport()
				return nil
			}
		}
		m.activePanel = LogsPanel
		m.logFollow = true
		m.logViewport.GotoBottom()
		c := m.selectedContainer()
		if c != nil && m.stream == nil {
			return m.selectAndStreamContainerLogs()
		}
		return nil
	}

	if matchesKey(msg, keys.Tab...) {
		if m.activePanel == ListPanel {
			m.activePanel = LogsPanel
			m.logFollow = true
			m.logViewport.GotoBottom()
			c := m.selectedContainer()
			if c != nil && m.stream == nil {
				return m.selectAndStreamContainerLogs()
			}
		} else {
			m.activePanel = ListPanel
			m.refreshListViewport()
		}
		return nil
	}

	if matchesKey(msg, keys.ResizeLeft...) {
		m.leftPanelRatio -= resizeStep
		if m.leftPanelRatio < minLeftPanelRatio {
			m.leftPanelRatio = minLeftPanelRatio
		}
		return m.handleResize(tea.WindowSizeMsg{Width: m.width, Height: m.height})
	}
	if matchesKey(msg, keys.ResizeRight...) {
		m.leftPanelRatio += resizeStep
		if m.leftPanelRatio > maxLeftPanelRatio {
			m.leftPanelRatio = maxLeftPanelRatio
		}
		return m.handleResize(tea.WindowSizeMsg{Width: m.width, Height: m.height})
	}

	if matchesKey(msg, keys.ClearLogs...) {
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.confirmClearLogs = true
		return nil
	}

	if m.activePanel == LogsPanel {
		return m.handleLogsKeys(msg)
	}
	return m.handleListKeys(msg)
}

func (m *Model) openThemeMenu() {
	m.showThemeMenu = true
	m.initialTheme = m.cfg.Theme
	m.themeCursor = 0
	for i, t := range ui.Themes {
		if strings.EqualFold(t.Name, m.cfg.Theme) {
			m.themeCursor = i
			break
		}
	}
}

func handleViewportScrollKey(vp *viewport.Model, key string) bool {
	switch key {
	case "up", "k":
		vp.LineUp(1)
	case "down", "j":
		vp.LineDown(1)
	case "pgup", "ctrl+u":
		vp.PageUp()
	case "pgdown", "ctrl+d":
		vp.PageDown()
	case "home", "g":
		vp.GotoTop()
	case "end", "G":
		vp.GotoBottom()
	default:
		return false
	}
	return true
}

func (m *Model) handleInspectKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc", "q", "i":
		m.showInspect = false
		m.inspectContent = ""
		return nil
	case "tab":
		m.inspectRawMode = !m.inspectRawMode
		m.refreshInspectViewportContent()
		m.inspectViewport.GotoTop()
		return nil
	case "y":
		if m.inspectContent != "" {
			if err := clipboard.Write(m.inspectContent); err != nil {
				m.setStatus("✗ Clipboard not available")
			} else {
				m.setStatus("📋 Inspect JSON copied")
			}
		}
		return nil
	default:
		handleViewportScrollKey(&m.inspectViewport, msg.String())
	}
	return nil
}

func (m *Model) handleRemoveConfirmation(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "y", "Y":
		c := m.selectedContainer()
		m.confirmRemove = false
		if c == nil {
			return nil
		}
		m.markContainerLoading(c.ID)
		m.setStatus("⟳ removing " + c.Name + "…")
		return m.containerActionCmd(c.ID, "remove")
	case "n", "N", "esc":
		m.confirmRemove = false
	}
	return nil
}

func (m *Model) handleBatchConfirmation(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "y", "Y":
		action := m.confirmBatchAction
		projName := m.batchProjectName
		m.confirmBatchAction = ""
		m.batchProjectName = ""

		if action == "compose_down" {
			m.setStatus(fmt.Sprintf("⟳ compose down for %s…", projName))
			for i, c := range m.containers {
				if c.ComposeProject == projName {
					m.containers[i].loading = true
				}
			}
			m.refreshListViewport()
			return composeCmd(m.provider, projName, "down")
		}

		var ids []string
		for i, c := range m.containers {
			if c.ComposeProject == projName {
				ids = append(ids, c.ID)
				m.containers[i].loading = true
			}
		}
		if len(ids) == 0 {
			return nil
		}

		realAction := strings.TrimPrefix(action, "batch_")
		m.setStatus(fmt.Sprintf("⟳ %s all containers in %s…", realAction, projName))
		m.refreshListViewport()
		return m.batchActionCmd(projName, realAction, ids)

	case "n", "N", "esc":
		m.confirmBatchAction = ""
		m.batchProjectName = ""
	}
	return nil
}

func (m *Model) handleFilterKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc":
		m.filtering = false
		m.filterInput.Blur()
		m.filterInput.SetValue("")
		m.filterQuery = ""
		m.cursor = 0
		m.invalidateTreeNodes()
		m.refreshListViewport()
		return nil

	case "enter":
		m.filtering = false
		m.filterInput.Blur()
		m.refreshListViewport()
		return nil

	case "up", "down":
		m.filtering = false
		m.filterInput.Blur()
		return m.handleListKeys(msg)
	}

	var cmd tea.Cmd
	m.filterInput, cmd = m.filterInput.Update(msg)
	m.filterQuery = m.filterInput.Value()
	m.invalidateTreeNodes()

	nodes := m.VisibleTreeNodes()
	if m.cursor >= len(nodes) {
		m.cursor = max(0, len(nodes)-1)
	}
	m.refreshListViewport()
	return cmd
}

func (m *Model) selectAndStreamContainerLogs() tea.Cmd {
	m.cancelStream()
	m.logLines = nil
	m.refreshLogViewportContent()
	c := m.selectedContainer()
	if c == nil {
		return nil
	}
	streamCmd := m.startLogStream(c.ID)
	if fetchCmd := m.maybeFetchInspectDetails(c.ID); fetchCmd != nil {
		return tea.Batch(streamCmd, fetchCmd)
	}
	return streamCmd
}

func (m *Model) handleListKeys(msg tea.KeyMsg) tea.Cmd {
	nodes := m.VisibleTreeNodes()
	node := m.selectedNode()

	switch {
	case matchesKey(msg, keys.Filter...):
		m.filtering = true
		m.filterInput.Focus()
		m.refreshListViewport()
		return textinput.Blink

	case matchesKey(msg, keys.Prune...):
		m.showPruneModal = true
		m.pruneAll = false
		return nil

	case matchesKey(msg, keys.SettingsModal...):
		m.showSettingsModal = true
		m.settingsCursor = 0
		m.settingsEditing = false
		return nil

	case matchesKey(msg, keys.ComposeUp...):
		if node != nil && node.Type == NodeProjectHeader {
			m.setStatus(fmt.Sprintf("⟳ compose up for %s…", node.ProjectName))
			for i, c := range m.containers {
				if c.ComposeProject == node.ProjectName {
					m.containers[i].loading = true
				}
			}
			m.refreshListViewport()
			return composeCmd(m.provider, node.ProjectName, "up")
		}

	case matchesKey(msg, keys.ComposeDown...):
		if node != nil && node.Type == NodeProjectHeader {
			m.confirmBatchAction = "compose_down"
			m.batchProjectName = node.ProjectName
			return nil
		}

	case msg.String() == " " || msg.String() == "left" || msg.String() == "right" || msg.String() == "h" || msg.String() == "l":
		if node != nil && node.Type == NodeProjectHeader {
			m.toggleProjectExpanded(node.ProjectName)
			m.refreshListViewport()
			return nil
		}

	case matchesKey(msg, keys.Exec...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		if !c.IsRunning() {
			m.setStatus("✗ Container must be running to exec shell")
			return nil
		}
		if m.provider == nil {
			m.setStatus("✗ No container engine connected")
			return nil
		}
		return tea.ExecProcess(m.provider.ExecCmd(c.ID), func(err error) tea.Msg {
			return execDoneMsg{err: err}
		})

	case matchesKey(msg, keys.Inspect...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.setStatus("⟳ inspecting " + c.Name + "…")
		return inspectCmd(m.provider, c.ID, inspectPurposeModal)

	case matchesKey(msg, keys.Remove...):
		if node != nil && node.Type == NodeProjectHeader {
			m.confirmBatchAction = "batch_remove"
			m.batchProjectName = node.ProjectName
			return nil
		}
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.confirmRemove = true
		return nil

	case matchesKey(msg, keys.Pause...):
		c := m.selectedContainer()
		if c == nil || c.loading {
			return nil
		}
		if c.Status == domain.StatusPaused {
			m.markContainerLoading(c.ID)
			m.setStatus("⟳ unpausing " + c.Name + "…")
			return m.containerActionCmd(c.ID, "unpause")
		} else if c.IsRunning() {
			m.markContainerLoading(c.ID)
			m.setStatus("⟳ pausing " + c.Name + "…")
			return m.containerActionCmd(c.ID, "pause")
		} else {
			m.setStatus("✗ Container must be running to pause")
			return nil
		}

	case matchesKey(msg, keys.OpenPort...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		port := extractHostPort(c.Ports)
		if port == "" {
			m.setStatus("✗ No exposed host ports found for " + c.Name)
			return nil
		}
		m.setStatus("✓ Opening http://localhost:" + port + "…")
		return openBrowserCmd(port)

	case matchesKey(msg, keys.CopyInfo...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		info := fmt.Sprintf("ID: %s\nName: %s\nImage: %s\nStatus: %s\nPorts: %s", c.ID, c.Name, c.Image, c.Status, c.Ports)
		if err := clipboard.Write(info); err != nil {
			m.setStatus("✗ Clipboard not available")
		} else {
			m.setStatus("📋 Container info copied")
		}
		return nil

	case matchesKey(msg, keys.CopyID...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		if err := clipboard.Write(c.ID); err != nil {
			m.setStatus("✗ Clipboard not available")
		} else {
			m.setStatus("📋 Copied ID: " + shortID(c.ID))
		}
		return nil

	case matchesKey(msg, keys.PageUp...):
		if len(nodes) > 0 {
			m.cursor -= 5
			if m.cursor < 0 {
				m.cursor = 0
			}
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.PageDown...):
		if len(nodes) > 0 {
			m.cursor += 5
			if m.cursor > len(nodes)-1 {
				m.cursor = len(nodes) - 1
			}
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.Top...):
		if len(nodes) > 0 && m.cursor != 0 {
			m.cursor = 0
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.End...):
		if len(nodes) > 0 && m.cursor != len(nodes)-1 {
			m.cursor = len(nodes) - 1
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.Up...):
		if m.cursor > 0 {
			m.cursor--
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.Down...):
		if m.cursor < len(nodes)-1 {
			m.cursor++
			m.refreshListViewport()
			return m.selectAndStreamContainerLogs()
		}

	case matchesKey(msg, keys.Enter...):
		if node != nil && node.Type == NodeProjectHeader {
			m.toggleProjectExpanded(node.ProjectName)
			m.refreshListViewport()
			return nil
		}
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.activePanel = LogsPanel
		m.logFollow = true
		return m.selectAndStreamContainerLogs()

	case matchesKey(msg, keys.Graph...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		m.showGraphModal = true
		m.graphViewport.GotoTop()
		return nil

	case matchesKey(msg, keys.Toggle...):
		if node != nil && node.Type == NodeProjectHeader {
			action := "batch_start"
			if node.RunningCount == node.TotalCount {
				action = "batch_stop"
			}
			m.confirmBatchAction = action
			m.batchProjectName = node.ProjectName
			return nil
		}
		c := m.selectedContainer()
		if c == nil || c.loading {
			return nil
		}
		if c.IsRunning() {
			m.markContainerLoading(c.ID)
			m.setStatus("⟳ stop…")
			return m.containerActionCmd(c.ID, "stop")
		}
		if hasConflict, otherName, port := m.detectPortConflict(c); hasConflict {
			m.confirmPortConflict = true
			m.conflictingContainer = otherName
			m.conflictingPort = port
			m.pendingStartTarget = c.ID
			return nil
		}
		return m.startContainerOptimistic(c.ID, c.Name)

	case matchesKey(msg, keys.Restart...):
		if node != nil && node.Type == NodeProjectHeader {
			m.confirmBatchAction = "batch_restart"
			m.batchProjectName = node.ProjectName
			return nil
		}
		c := m.selectedContainer()
		if c == nil || c.loading {
			return nil
		}
		m.markContainerLoading(c.ID)
		m.setStatus("⟳ restarting…")
		return m.containerActionCmd(c.ID, "restart")

	case matchesKey(msg, keys.RedisKeys...):
		c := m.selectedContainer()
		if c == nil {
			return nil
		}
		if !c.IsRedis() {
			m.setStatus("✗ Selected container is not a Redis instance")
			return nil
		}
		if !c.IsRunning() {
			m.setStatus("✗ Container must be running to inspect Redis keys")
			return nil
		}
		m.showRedisModal = true
		m.redisLoading = true
		m.redisContainerID = c.ID
		m.redisKeys = nil
		m.redisCursor = 0
		m.redisFilterQuery = ""
		m.redisFilterInput.SetValue("")
		m.redisFilterInput.Blur()
		m.redisFiltering = false
		m.confirmRedisDelete = false
		m.confirmRedisFlush = false
		m.redisError = ""
		m.setStatus("⟳ Loading Redis keys for " + c.Name + "…")
		return loadRedisKeysCmd(m.provider, c.ID)
	}
	return nil
}

func (m *Model) handleLogSearchKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc":
		m.logSearching = false
		m.logSearchInput.Blur()
		m.logSearchInput.SetValue("")
		m.logSearchQuery = ""
		m.logCompiledRegex = nil
		m.logRegexError = ""
		m.refreshLogViewportContent()
		return nil

	case "enter":
		m.logSearching = false
		m.logSearchInput.Blur()
		m.refreshLogViewportContent()
		return nil
	}

	var cmd tea.Cmd
	m.logSearchInput, cmd = m.logSearchInput.Update(msg)
	m.logSearchQuery = m.logSearchInput.Value()
	m.recompileLogRegex()
	m.refreshLogViewportContent()
	return cmd
}

func sanitizeFilenamePart(name string) string {
	name = strings.TrimPrefix(strings.TrimSpace(name), "/")
	var sb strings.Builder
	for _, r := range name {
		if unicode.IsLetter(r) || unicode.IsDigit(r) || r == '-' || r == '_' {
			sb.WriteRune(r)
		} else if r == ' ' || r == '.' {
			sb.WriteRune('-')
		}
	}
	res := strings.Trim(sb.String(), "-")
	if res == "" {
		return "app"
	}
	return res
}

func (m *Model) filteredLogLinesForExport() (string, []string) {
	c := m.selectedContainer()
	containerName := "app"
	if c != nil && c.Name != "" {
		containerName = sanitizeFilenamePart(c.Name)
	}
	dateStr := time.Now().Format("2006-01-02")
	filename := fmt.Sprintf("./%s-logs-%s.log", containerName, dateStr)

	query := strings.TrimSpace(m.logSearchQuery)
	queryLower := strings.ToLower(query)
	linesToSave := make([]string, 0, len(m.logLines))
	for _, l := range m.logLines {
		if !matchSeverity(l, m.logSeverityFilter) {
			continue
		}
		if query != "" {
			if m.logRegexSearch && m.logCompiledRegex != nil {
				if !m.logCompiledRegex.MatchString(l) {
					continue
				}
			} else if !strings.Contains(strings.ToLower(l), queryLower) {
				continue
			}
		}
		linesToSave = append(linesToSave, l)
	}
	return filename, linesToSave
}

func (m *Model) exportLogsToFile() tea.Cmd {
	if len(m.logLines) == 0 {
		m.setStatus("✗ No logs to export")
		return nil
	}
	filename, linesToSave := m.filteredLogLinesForExport()
	content := strings.Join(linesToSave, "\n") + "\n"
	err := os.WriteFile(filename, []byte(content), 0600)
	if err != nil {
		m.setStatus(fmt.Sprintf("✗ Failed to export logs: %v", err))
	} else {
		m.setStatus(fmt.Sprintf("✓ Saved %d log lines to %s", len(linesToSave), filename))
	}
	return nil
}

func (m *Model) handleLogsKeys(msg tea.KeyMsg) tea.Cmd {
	switch {
	case matchesKey(msg, keys.Filter...):
		m.logSearching = true
		m.logSearchInput.Focus()
		return textinput.Blink

	case matchesKey(msg, keys.SaveLogs...):
		if len(m.logLines) == 0 {
			m.setStatus("✗ No logs to export")
			return nil
		}
		filename, linesToSave := m.filteredLogLinesForExport()
		m.setStatus("⟳ Exporting logs…")
		return exportLogsCmd(filename, linesToSave)

	case matchesKey(msg, keys.ToggleTimestamps...):
		m.showTimestamps = !m.showTimestamps
		if m.showTimestamps {
			m.setStatus("Timestamps: ON")
		} else {
			m.setStatus("Timestamps: OFF")
		}
		if c := m.selectedContainer(); c != nil {
			m.logLines = nil
			m.refreshLogViewportContent()
			return m.startLogStream(c.ID)
		}
		return nil

	case matchesKey(msg, keys.ToggleRegex...):
		m.logRegexSearch = !m.logRegexSearch
		if m.logRegexSearch {
			m.setStatus("Regex search: ON")
		} else {
			m.setStatus("Regex search: OFF")
		}
		m.recompileLogRegex()
		m.refreshLogViewportContent()
		return nil

	case matchesKey(msg, keys.SeverityFilter...):
		m.logSeverityFilter = (m.logSeverityFilter + 1) % 4
		names := []string{"ALL", "INFO+", "WARN+", "ERROR only"}
		m.setStatus("Severity filter: " + names[m.logSeverityFilter])
		m.refreshLogViewportContent()
		return nil

	case matchesKey(msg, keys.NextMatch...):
		if m.logMatchCount > 0 && len(m.logMatchLineIndices) > 0 {
			m.logMatchIndex = (m.logMatchIndex % m.logMatchCount) + 1
			targetLine := m.logMatchLineIndices[m.logMatchIndex-1]
			m.logViewport.SetYOffset(targetLine)
			m.logFollow = false
			m.setStatus(fmt.Sprintf("Match [%d/%d]", m.logMatchIndex, m.logMatchCount))
		}
		return nil

	case matchesKey(msg, keys.PrevMatch...):
		if m.logMatchCount > 0 && len(m.logMatchLineIndices) > 0 {
			m.logMatchIndex = ((m.logMatchIndex - 2 + m.logMatchCount) % m.logMatchCount) + 1
			targetLine := m.logMatchLineIndices[m.logMatchIndex-1]
			m.logViewport.SetYOffset(targetLine)
			m.logFollow = false
			m.setStatus(fmt.Sprintf("Match [%d/%d]", m.logMatchIndex, m.logMatchCount))
		}
		return nil

	case matchesKey(msg, keys.Esc...):
		if m.logSearchQuery != "" {
			m.logSearchQuery = ""
			m.logSearchInput.SetValue("")
			m.logCompiledRegex = nil
			m.logRegexError = ""
			m.refreshLogViewportContent()
			return nil
		}
		m.cancelStream()
		m.activePanel = ListPanel
		m.logLines = nil
		m.refreshLogViewportContent()
		m.refreshListViewport()

	case matchesKey(msg, keys.Follow...):
		m.logFollow = !m.logFollow
		if m.logFollow {
			m.logViewport.GotoBottom()
			m.setStatus("Follow: ON")
		} else {
			m.setStatus("Follow: OFF")
		}

	case matchesKey(msg, keys.Top...):
		m.logViewport.GotoTop()
		m.logFollow = false

	case matchesKey(msg, keys.Up...):
		m.logViewport.LineUp(1)
		m.logFollow = false

	case matchesKey(msg, keys.Down...):
		m.logViewport.LineDown(1)
		if m.logViewport.AtBottom() {
			m.logFollow = true
		}

	case matchesKey(msg, keys.PageUp...):
		m.logViewport.PageUp()
		m.logFollow = false

	case matchesKey(msg, keys.PageDown...):
		m.logViewport.PageDown()
		if m.logViewport.AtBottom() {
			m.logFollow = true
		}

	case matchesKey(msg, keys.End...):
		m.logViewport.GotoBottom()
		m.logFollow = true
	}
	return nil
}

func (m *Model) startLogStream(containerID string) tea.Cmd {
	m.cancelStream()
	m.logContainerID = containerID
	if m.logClearedView != nil && m.logClearedView[containerID] {
		return openLogStreamTailCmd(m.provider, containerID, 0, m.showTimestamps)
	}
	maxTail := m.cfg.LogTailLimit
	if maxTail <= 0 {
		maxTail = logTailLines
	}
	tail := m.logViewport.Height
	if tail <= 0 {
		tail = maxTail
	}
	if tail > maxTail {
		tail = maxTail
	}
	return openLogStreamTailCmd(m.provider, containerID, tail, m.showTimestamps)
}

func (m *Model) handleClearLogsConfirmation(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "y", "Y":
		c := m.selectedContainer()
		m.confirmClearLogs = false
		if c == nil {
			return nil
		}
		m.cancelStream()
		m.setStatus("⟳ Clearing " + m.engine + " logs for " + c.Name + "…")
		return clearContainerLogsCmd(m.provider, c.ID)
	case "v", "V":
		c := m.selectedContainer()
		m.confirmClearLogs = false
		if c == nil {
			return nil
		}
		if m.logClearedView == nil {
			m.logClearedView = make(map[string]bool)
		}
		m.logClearedView[c.ID] = true
		m.logLines = nil
		m.refreshLogViewportContent()
		m.setStatus("✓ Log view cleared for " + c.Name + " (new logs only)")
		return m.startLogStream(c.ID)
	case "n", "N", "esc":
		m.confirmClearLogs = false
	}
	return nil
}

func (m *Model) markContainerLoading(id string) {
	for i := range m.containers {
		if m.containers[i].ID == id {
			m.containers[i].loading = true
			break
		}
	}
	m.refreshListViewport()
}

func isValidHelpSearchKey(msg tea.KeyMsg) bool {
	if msg.Type == tea.KeyRunes {
		if len(msg.Runes) == 0 {
			return false
		}
		for _, r := range msg.Runes {
			if strings.ContainsRune("[]<>;~\\`^=", r) {
				return false
			}
			if !unicode.IsLetter(r) && !unicode.IsDigit(r) && !strings.ContainsRune(" -_/+.:@", r) {
				return false
			}
		}
		return true
	}
	if msg.Type == tea.KeySpace || msg.Type == tea.KeyBackspace || msg.Type == tea.KeyDelete {
		return true
	}
	return false
}

func (m *Model) handleHelpKeys(msg tea.KeyMsg) tea.Cmd {
	str := msg.String()
	switch str {
	case "ctrl+c":
		m.quitting = true
		m.cancelStream()
		return tea.Quit

	case "esc":
		if m.helpSearchInput.Value() != "" {
			m.helpSearchInput.Reset()
			m.helpViewport.GotoTop()
			return nil
		}
		m.showHelp = false
		m.helpSearchInput.Blur()
		return nil

	case "?", "ctrl+p":
		m.showHelp = false
		m.helpSearchInput.Reset()
		m.helpSearchInput.Blur()
		return nil

	case "enter":
		return nil

	case "up":
		m.helpViewport.LineUp(1)
		return nil

	case "down":
		m.helpViewport.LineDown(1)
		return nil

	case "pgup":
		m.helpViewport.LineUp(6)
		return nil

	case "pgdown":
		m.helpViewport.LineDown(6)
		return nil

	case "ctrl+u":
		if m.helpSearchInput.Value() != "" {
			m.helpSearchInput.Reset()
			m.helpViewport.GotoTop()
			return nil
		}
		m.helpViewport.LineUp(6)
		return nil

	case "ctrl+d":
		m.helpViewport.LineDown(6)
		return nil

	case "home":
		m.helpViewport.GotoTop()
		return nil

	case "end":
		m.helpViewport.GotoBottom()
		return nil
	}

	if !isValidHelpSearchKey(msg) {
		return nil
	}

	oldVal := m.helpSearchInput.Value()
	var cmd tea.Cmd
	m.helpSearchInput, cmd = m.helpSearchInput.Update(msg)
	if m.helpSearchInput.Value() != oldVal {
		m.helpViewport.GotoTop()
	}
	return cmd
}

func (m *Model) startContainerOptimistic(id, name string) tea.Cmd {
	for i := range m.containers {
		if m.containers[i].ID == id {
			m.containers[i].loading = true
			m.containers[i].starting = true
			break
		}
	}
	sortContainerItems(m.containers)
	m.invalidateTreeNodes()

	nodes := m.VisibleTreeNodes()
	for i, n := range nodes {
		if n.Type == NodeContainerItem && n.Container != nil && n.Container.ID == id {
			m.cursor = i
			break
		}
	}

	m.refreshListViewport()
	m.setStatus("⟳ starting " + name + "…")
	return m.containerActionCmd(id, "start")
}

func (m *Model) handleThemeMenuKeys(msg tea.KeyMsg) tea.Cmd {
	switch {
	case matchesKey(msg, keys.Esc...) || msg.String() == "q" || msg.String() == "T":
		m.showThemeMenu = false
		ui.ApplyTheme(m.initialTheme)
		m.refreshListViewport()
		m.refreshLogViewportContent()
		return nil

	case matchesKey(msg, keys.Up...):
		if m.themeCursor > 0 {
			m.themeCursor--
		} else {
			m.themeCursor = len(ui.Themes) - 1
		}
		ui.ApplyTheme(ui.Themes[m.themeCursor].Name)
		m.refreshListViewport()
		m.refreshLogViewportContent()
		return nil

	case matchesKey(msg, keys.Down...):
		if m.themeCursor < len(ui.Themes)-1 {
			m.themeCursor++
		} else {
			m.themeCursor = 0
		}
		ui.ApplyTheme(ui.Themes[m.themeCursor].Name)
		m.refreshListViewport()
		m.refreshLogViewportContent()
		return nil

	case matchesKey(msg, keys.Enter...):
		selectedTheme := ui.Themes[m.themeCursor].Name
		m.cfg.Theme = selectedTheme
		m.showThemeMenu = false
		if err := config.Save(m.cfg); err != nil {
			m.setStatus("✗ Failed to save config: " + err.Error())
		} else {
			m.setStatus("✓ Theme set to " + selectedTheme)
		}
		ui.ApplyTheme(selectedTheme)
		m.refreshListViewport()
		m.refreshLogViewportContent()
		return nil
	}
	return nil
}

func (m *Model) handleEnvModalKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc", "q", "E", "e":
		m.showEnvModal = false
		return nil
	case "m":
		m.envMaskSecrets = !m.envMaskSecrets
		if m.envMaskSecrets {
			m.setStatus("🔒 Secrets masked")
		} else {
			m.setStatus("🔓 Secrets revealed")
		}
	default:
		handleViewportScrollKey(&m.envViewport, msg.String())
	}
	return nil
}

func (m *Model) handleHealthModalKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc", "q", "H", "h":
		m.showHealthModal = false
		return nil
	default:
		handleViewportScrollKey(&m.healthViewport, msg.String())
	}
	return nil
}

func (m *Model) handleGraphModalKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "esc", "q", "M", "m":
		m.showGraphModal = false
		return nil
	default:
		handleViewportScrollKey(&m.graphViewport, msg.String())
	}
	return nil
}

func (m *Model) handlePortConflictConfirmation(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "y", "Y", "enter":
		m.confirmPortConflict = false
		targetID := m.pendingStartTarget
		m.pendingStartTarget = ""
		c := m.containerByID(targetID)
		if c != nil {
			return m.startContainerOptimistic(c.ID, c.Name)
		}
		return nil
	case "n", "N", "esc":
		m.confirmPortConflict = false
		m.pendingStartTarget = ""
		m.setStatus("Port conflict start cancelled")
		return nil
	}
	return nil
}

func (m *Model) handlePruneModalKeys(msg tea.KeyMsg) tea.Cmd {
	switch msg.String() {
	case "y", "Y", "enter":
		m.showPruneModal = false
		if m.provider == nil {
			m.setStatus("✗ No container engine connected")
			return nil
		}
		m.setStatus("⟳ running system prune…")
		return pruneCmd(m.provider, m.pruneAll)
	case "a", "A":
		m.pruneAll = !m.pruneAll
		return nil
	case "n", "N", "esc", "q":
		m.showPruneModal = false
		m.setStatus("System prune cancelled")
		return nil
	}
	return nil
}

func (m *Model) handleSettingsModalKeys(msg tea.KeyMsg) tea.Cmd {
	if m.settingsEditing {
		switch msg.String() {
		case "esc":
			m.settingsEditing = false
			m.settingsInput.Blur()
			return nil
		case "enter":
			val := strings.TrimSpace(m.settingsInput.Value())
			switch m.settingsCursor {
			case 1: // Metrics Interval
				if n, err := strconv.Atoi(val); err == nil && n > 0 {
					m.cfg.MetricsInterval = n
					m.refreshInterval = time.Duration(n) * time.Second
				}
			case 2: // Log Line Limit
				if n, err := strconv.Atoi(val); err == nil && n > 0 {
					m.cfg.LogLineLimit = n
					m.logLineLimit = n
				}
			case 3: // Log Tail Limit
				if n, err := strconv.Atoi(val); err == nil && n > 0 {
					m.cfg.LogTailLimit = n
				}
			}
			m.settingsEditing = false
			m.settingsInput.Blur()
			_ = config.Save(m.cfg)
			m.setStatus("✓ Setting updated")
			return nil
		}
		var cmd tea.Cmd
		m.settingsInput, cmd = m.settingsInput.Update(msg)
		return cmd
	}

	numSettings := 5
	switch msg.String() {
	case "esc", "q", "S":
		m.showSettingsModal = false
		return nil
	case "up", "k":
		if m.settingsCursor > 0 {
			m.settingsCursor--
		} else {
			m.settingsCursor = numSettings - 1
		}
	case "down", "j":
		if m.settingsCursor < numSettings-1 {
			m.settingsCursor++
		} else {
			m.settingsCursor = 0
		}
	case "enter", " ":
		switch m.settingsCursor {
		case 0: // Theme
			m.showSettingsModal = false
			m.openThemeMenu()
		case 1: // Metrics Interval
			m.settingsEditing = true
			m.settingsInput.SetValue(strconv.Itoa(m.cfg.MetricsInterval))
			m.settingsInput.Focus()
			return textinput.Blink
		case 2: // Log Line Limit
			m.settingsEditing = true
			m.settingsInput.SetValue(strconv.Itoa(m.cfg.LogLineLimit))
			m.settingsInput.Focus()
			return textinput.Blink
		case 3: // Log Tail Limit
			m.settingsEditing = true
			m.settingsInput.SetValue(strconv.Itoa(m.cfg.LogTailLimit))
			m.settingsInput.Focus()
			return textinput.Blink
		case 4: // Show Timestamps
			m.cfg.ShowTimestamps = !m.cfg.ShowTimestamps
			m.showTimestamps = m.cfg.ShowTimestamps
			_ = config.Save(m.cfg)
			m.setStatus(fmt.Sprintf("Timestamps: %t", m.showTimestamps))
		}
	}
	return nil
}

func (m *Model) handleRedisModalKeys(msg tea.KeyMsg) tea.Cmd {
	if m.confirmRedisDelete {
		switch msg.String() {
		case "y", "Y", "enter":
			m.confirmRedisDelete = false
			key := m.redisKeyToDelete
			m.redisKeyToDelete = ""
			m.redisLoading = true
			m.setStatus("⟳ deleting Redis key " + key + "…")
			return deleteRedisKeyCmd(m.provider, m.redisContainerID, key)
		case "n", "N", "esc":
			m.confirmRedisDelete = false
			m.redisKeyToDelete = ""
			return nil
		}
		return nil
	}

	if m.confirmRedisFlush {
		switch msg.String() {
		case "y", "Y", "enter":
			m.confirmRedisFlush = false
			m.redisLoading = true
			m.setStatus("⟳ flushing all Redis keys…")
			return flushRedisDBCmd(m.provider, m.redisContainerID)
		case "n", "N", "esc":
			m.confirmRedisFlush = false
			return nil
		}
		return nil
	}

	if m.redisFiltering {
		switch msg.String() {
		case "esc":
			m.redisFiltering = false
			m.redisFilterInput.Blur()
			m.redisFilterInput.SetValue("")
			m.redisFilterQuery = ""
			m.redisCursor = 0
			return nil
		case "enter":
			m.redisFiltering = false
			m.redisFilterInput.Blur()
			return nil
		case "up", "down":
			m.redisFiltering = false
			m.redisFilterInput.Blur()
		default:
			var cmd tea.Cmd
			m.redisFilterInput, cmd = m.redisFilterInput.Update(msg)
			m.redisFilterQuery = m.redisFilterInput.Value()
			m.redisCursor = 0
			return cmd
		}
	}

	filteredKeys := m.filteredRedisKeys()
	switch msg.String() {
	case "esc", "q", "K":
		m.showRedisModal = false
		m.redisFiltering = false
		m.redisFilterQuery = ""
		m.redisFilterInput.SetValue("")
		return nil
	case "/":
		m.redisFiltering = true
		m.redisFilterInput.Focus()
		return textinput.Blink
	case "up", "k":
		if m.redisCursor > 0 {
			m.redisCursor--
		}
	case "down", "j":
		if m.redisCursor < len(filteredKeys)-1 {
			m.redisCursor++
		}
	case "pgup", "ctrl+u":
		m.redisCursor -= 5
		if m.redisCursor < 0 {
			m.redisCursor = 0
		}
	case "pgdown", "ctrl+d":
		m.redisCursor += 5
		if m.redisCursor > len(filteredKeys)-1 {
			m.redisCursor = max(0, len(filteredKeys)-1)
		}
	case "home", "g":
		m.redisCursor = 0
	case "end", "G":
		m.redisCursor = max(0, len(filteredKeys)-1)
	case "r":
		m.redisLoading = true
		m.setStatus("⟳ refreshing Redis keys…")
		return loadRedisKeysCmd(m.provider, m.redisContainerID)
	case "d", "delete":
		if len(filteredKeys) > 0 && m.redisCursor >= 0 && m.redisCursor < len(filteredKeys) {
			m.confirmRedisDelete = true
			m.redisKeyToDelete = filteredKeys[m.redisCursor]
		}
	case "X", "F":
		if len(m.redisKeys) > 0 {
			m.confirmRedisFlush = true
		}
	}
	return nil
}


