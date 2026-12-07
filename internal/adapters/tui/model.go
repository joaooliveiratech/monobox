package tui

import (
	"bufio"
	"context"
	"fmt"
	"io"
	"regexp"
	"sort"
	"strings"
	"time"

	"github.com/charmbracelet/bubbles/textinput"
	"github.com/charmbracelet/bubbles/viewport"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"

	"github.com/joaooliveiratech/monobox/internal/domain"
	"github.com/joaooliveiratech/monobox/internal/pkg/config"
	"github.com/joaooliveiratech/monobox/internal/pkg/ui"
)

var Version = "0.0.9"

const (
	minTerminalWidth  = 40
	minTerminalHeight = 10
	footerOverhead    = 3

	logTailLines    = 100
	logLineLimit    = 100
	refreshInterval = 5 * time.Second

	statusClearDuration = 3 * time.Second
	splashMinDuration   = 650 * time.Millisecond
	splashTickInterval  = 90 * time.Millisecond
	wheelDebounce       = 90 * time.Millisecond

	defaultRatio      = 0.40
	minLeftPanelRatio = 0.20
	maxLeftPanelRatio = 0.80
	resizeStep        = 0.05

	minPanelWidth  = 20
	minPanelHeight = 5

	containerRowHeight = 1
)

type Panel int

const (
	ListPanel Panel = iota
	LogsPanel
)

type NodeType int

const (
	NodeProjectHeader NodeType = iota
	NodeContainerItem
)

type TreeNode struct {
	Type          NodeType
	ProjectName   string
	Expanded      bool
	Container     *containerItem
	TotalCount    int
	RunningCount  int
	IsLastInGroup bool
}

type containerItem struct {
	domain.Container
	loading  bool
	starting bool
}

type logStream struct {
	containerID string
	reader      io.Closer
	scanner     *bufio.Scanner
	ctx         context.Context
	cancel      context.CancelFunc
}

const maxStatsHistoryLen = 20

type StatsHistory struct {
	CPU []float64
	Mem []float64
}

type Model struct {
	provider domain.ContainerProvider
	engine   string

	cfg             config.Config
	logLineLimit    int
	refreshInterval time.Duration

	containers       []containerItem
	expandedProjects map[string]bool
	statsHistory     map[string]*StatsHistory
	cursor           int
	activePanel      Panel

	filterInput textinput.Model
	filtering   bool
	filterQuery string

	logLines       []string
	logFollow      bool
	stream         *logStream
	logContainerID string
	logViewport    viewport.Model
	listViewport   viewport.Model

	logSearchInput textinput.Model
	logSearching   bool
	logSearchQuery string
	showTimestamps bool

	confirmClearLogs   bool
	confirmRemove      bool
	confirmBatchAction string
	batchProjectName   string

	showInspect     bool
	inspectRawMode  bool
	inspectContent  string
	inspectViewport viewport.Model
	helpViewport    viewport.Model
	helpSearchInput textinput.Model
	envViewport     viewport.Model
	healthViewport  viewport.Model
	graphViewport   viewport.Model

	showEnvModal    bool
	envMaskSecrets  bool
	showHealthModal bool
	showGraphModal  bool
	showHelp        bool
	showThemeMenu   bool
	themeCursor     int
	initialTheme    string

	showPruneModal bool
	pruneAll       bool

	showSettingsModal bool
	settingsCursor    int
	settingsEditing   bool
	settingsInput     textinput.Model

	showRedisModal      bool
	redisLoading        bool
	redisContainerID    string
	redisKeys           []string
	redisCursor         int
	redisFilterInput    textinput.Model
	redisFiltering      bool
	redisFilterQuery    string
	confirmRedisDelete  bool
	confirmRedisFlush   bool
	redisKeyToDelete    string
	redisError          string

	logSeverityFilter   int // 0: ALL, 1: INFO+, 2: WARN+, 3: ERROR
	logMatchCount       int
	logMatchIndex       int
	logMatchLineIndices []int

	logRegexSearch   bool
	logCompiledRegex *regexp.Regexp
	logRegexError    string

	confirmPortConflict  bool
	conflictingContainer string
	conflictingPort      string
	pendingStartTarget   string

	inspectDetailsCache map[string]*domain.ContainerInspectDetails
	inspectFetching     map[string]bool
	logClearedView      map[string]bool

	width          int
	height         int
	leftPanelRatio float64

	showSplash      bool
	splashReady     bool
	splashStartedAt time.Time
	splashFrame     int

	statusMsg   string
	statusMsgID int

	loading bool

	quitting bool

	cachedTreeNodes []TreeNode
	treeNodesDirty  bool
	lastWheelTime   time.Time
}

func NewModel(provider domain.ContainerProvider, engineName string) Model {
	cfg, err := config.Load()
	if err != nil {
		cfg = config.DefaultConfig()
	}
	ui.ApplyTheme(cfg.Theme)

	interval := time.Duration(cfg.MetricsInterval) * time.Second
	if interval <= 0 {
		interval = refreshInterval
	}
	limit := cfg.LogLineLimit
	if limit <= 0 {
		limit = logLineLimit
	}

	ti := textinput.New()
	ti.Placeholder = "filter containers..."
	ti.Prompt = "🔍 "
	ti.CharLimit = 50

	tiSearch := textinput.New()
	tiSearch.Placeholder = "search logs..."
	tiSearch.Prompt = "🔍 "
	tiSearch.CharLimit = 50

	tiSettings := textinput.New()
	tiSettings.Placeholder = "value"
	tiSettings.CharLimit = 40

	tiHelp := textinput.New()
	tiHelp.Placeholder = "Type to filter shortcuts..."
	tiHelp.Prompt = "🔍 "
	tiHelp.CharLimit = 50
	tiHelp.Width = 26

	tiRedis := textinput.New()
	tiRedis.Placeholder = "filter keys..."
	tiRedis.Prompt = "🔍 "
	tiRedis.CharLimit = 50

	return Model{
		provider:            provider,
		engine:              engineName,
		cfg:                 cfg,
		logLineLimit:        limit,
		refreshInterval:     interval,
		showTimestamps:      cfg.ShowTimestamps,
		activePanel:         ListPanel,
		leftPanelRatio:      defaultRatio,
		filterInput:         ti,
		logSearchInput:      tiSearch,
		settingsInput:       tiSettings,
		helpSearchInput:     tiHelp,
		redisFilterInput:    tiRedis,
		logViewport:         viewport.New(0, 0),
		listViewport:        viewport.New(0, 0),
		inspectViewport:     viewport.New(0, 0),
		helpViewport:        viewport.New(0, 0),
		envViewport:         viewport.New(0, 0),
		healthViewport:      viewport.New(0, 0),
		graphViewport:       viewport.New(0, 0),
		loading:             true,
		logFollow:           true,
		showSplash:          true,
		splashStartedAt:     time.Now(),
		envMaskSecrets:      true,
		expandedProjects:    make(map[string]bool),
		statsHistory:        make(map[string]*StatsHistory),
		inspectDetailsCache: make(map[string]*domain.ContainerInspectDetails),
		inspectFetching:     make(map[string]bool),
		logClearedView:      make(map[string]bool),
		treeNodesDirty:      true,
	}
}

func (m *Model) maybeHideSplash() {
	if !m.showSplash || !m.splashReady {
		return
	}
	if time.Since(m.splashStartedAt) >= splashMinDuration {
		m.showSplash = false
	}
}

func (m *Model) Init() tea.Cmd {
	return tea.Batch(
		m.loadContainersCmd(),
		m.loadStatsCmd(),
		splashTickCmd(),
	)
}

func matchesContainer(c domain.Container, query string) bool {
	if strings.Contains(strings.ToLower(c.Name), query) {
		return true
	}
	if strings.Contains(strings.ToLower(c.Image), query) {
		return true
	}
	if strings.Contains(strings.ToLower(c.Ports), query) {
		return true
	}
	if strings.Contains(strings.ToLower(string(c.Status)), query) {
		return true
	}
	if strings.Contains(strings.ToLower(c.ComposeProject), query) {
		return true
	}
	icon, label := containerIconAndLabel(c)
	if strings.Contains(strings.ToLower(icon), query) || strings.Contains(strings.ToLower(label), query) {
		return true
	}
	return false
}

func (m *Model) FilteredContainers() []containerItem {
	query := strings.ToLower(strings.TrimSpace(m.filterQuery))
	if query == "" {
		return m.containers
	}
	var res []containerItem
	for _, c := range m.containers {
		if matchesContainer(c.Container, query) {
			res = append(res, c)
		}
	}
	return res
}

func (m *Model) isProjectExpanded(proj string) bool {
	if m.expandedProjects == nil {
		return true
	}
	expanded, ok := m.expandedProjects[proj]
	if !ok {
		return true
	}
	return expanded
}

func (m *Model) toggleProjectExpanded(proj string) {
	if m.expandedProjects == nil {
		m.expandedProjects = make(map[string]bool)
	}
	m.expandedProjects[proj] = !m.isProjectExpanded(proj)
	m.invalidateTreeNodes()
}

func (m *Model) invalidateTreeNodes() {
	m.treeNodesDirty = true
	m.cachedTreeNodes = nil
}

func (m *Model) VisibleTreeNodes() []TreeNode {
	if !m.treeNodesDirty && m.cachedTreeNodes != nil {
		return m.cachedTreeNodes
	}

	query := strings.ToLower(strings.TrimSpace(m.filterQuery))
	if len(m.containers) == 0 {
		m.cachedTreeNodes = nil
		m.treeNodesDirty = false
		return nil
	}

	projectContainers := make(map[string][]*containerItem)
	var projectOrder []string
	var standalone []*containerItem

	for i := range m.containers {
		item := &m.containers[i]
		if query != "" && !matchesContainer(item.Container, query) {
			continue
		}
		proj := item.ComposeProject
		if proj != "" {
			if _, exists := projectContainers[proj]; !exists {
				projectOrder = append(projectOrder, proj)
			}
			projectContainers[proj] = append(projectContainers[proj], item)
		} else {
			standalone = append(standalone, item)
		}
	}

	if len(projectContainers) == 0 && len(standalone) == 0 {
		m.cachedTreeNodes = nil
		m.treeNodesDirty = false
		return nil
	}

	sort.Strings(projectOrder)

	var nodes []TreeNode
	for _, proj := range projectOrder {
		items := projectContainers[proj]
		running := 0
		for _, c := range items {
			if c.IsRunning() {
				running++
			}
		}

		isExpanded := m.isProjectExpanded(proj)
		if m.filterQuery != "" {
			isExpanded = true
		}

		nodes = append(nodes, TreeNode{
			Type:         NodeProjectHeader,
			ProjectName:  proj,
			Expanded:     isExpanded,
			TotalCount:   len(items),
			RunningCount: running,
		})

		if isExpanded {
			for i, c := range items {
				nodes = append(nodes, TreeNode{
					Type:          NodeContainerItem,
					ProjectName:   proj,
					Container:     c,
					IsLastInGroup: i == len(items)-1,
				})
			}
		}
	}

	for _, c := range standalone {
		nodes = append(nodes, TreeNode{
			Type:        NodeContainerItem,
			ProjectName: "",
			Container:   c,
		})
	}

	m.cachedTreeNodes = nodes
	m.treeNodesDirty = false
	return nodes
}

func (m *Model) selectedNode() *TreeNode {
	nodes := m.VisibleTreeNodes()
	if len(nodes) == 0 || m.cursor < 0 || m.cursor >= len(nodes) {
		return nil
	}
	return &nodes[m.cursor]
}

func (m *Model) selectedContainer() *containerItem {
	node := m.selectedNode()
	if node == nil || node.Type != NodeContainerItem {
		return nil
	}
	return node.Container
}

func (m Model) leftPanelWidth() int {
	ratio := m.leftPanelRatio
	if ratio <= 0 {
		ratio = defaultRatio
	}
	w := int(float64(m.width) * ratio)
	if w < minPanelWidth {
		w = minPanelWidth
	}
	return w
}

func (m Model) rightPanelWidth() int {
	return m.width - m.leftPanelWidth()
}

func (m Model) panelHeight() int {
	h := m.height - footerOverhead
	if h < minPanelHeight {
		h = minPanelHeight
	}
	return h
}

func (m *Model) setStatus(msg string) {
	m.statusMsg = msg
}

func (m *Model) cancelStream() {
	if m.stream != nil {
		m.stream.cancel()
		_ = m.stream.reader.Close()
		m.stream = nil
	}
}

func (m *Model) appendLogLine(line string) {
	limit := m.logLineLimit
	if limit <= 0 {
		limit = logLineLimit
	}
	m.logLines = append(m.logLines, line)
	if len(m.logLines) > limit {
		m.logLines = m.logLines[len(m.logLines)-limit:]
	}
}

func (m *Model) recompileLogRegex() {
	query := strings.TrimSpace(m.logSearchQuery)
	if query == "" || !m.logRegexSearch {
		m.logCompiledRegex = nil
		m.logRegexError = ""
		return
	}
	re, err := regexp.Compile("(?i)" + query)
	if err != nil {
		m.logCompiledRegex = nil
		m.logRegexError = err.Error()
	} else {
		m.logCompiledRegex = re
		m.logRegexError = ""
	}
}

var spinnerFrames = []string{"⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"}

func (m *Model) spinnerView() string {
	return spinnerFrames[m.splashFrame%len(spinnerFrames)]
}

func (m *Model) updateListViewportHeight() {
	headerHeight := 2
	footerHeight := 1
	bodyHeight := m.height - headerHeight - footerHeight
	if bodyHeight < 5 {
		bodyHeight = 5
	}
	panelHeight := bodyHeight - 1
	innerHeight := panelHeight - 1
	if innerHeight < 0 {
		innerHeight = 0
	}
	listHeight := innerHeight
	if m.filtering || m.filterQuery != "" {
		listHeight = max(0, innerHeight-1)
	}
	if listHeight > 0 {
		m.listViewport.Height = listHeight
	}
}

func (m *Model) refreshListViewport() {
	m.updateListViewportHeight()
	m.listViewport.SetContent(m.renderContainerListContent())
	m.ensureSelectedContainerVisible()
}

func (m *Model) ensureSelectedContainerVisible() {
	nodes := m.VisibleTreeNodes()
	if m.listViewport.Height <= 0 || len(nodes) == 0 {
		return
	}
	if m.cursor >= len(nodes) {
		m.cursor = max(0, len(nodes)-1)
	}
	rowTop := m.cursor * containerRowHeight
	rowBottom := rowTop + containerRowHeight - 1
	viewTop := m.listViewport.YOffset
	viewBottom := viewTop + m.listViewport.Height - 1
	if rowTop < viewTop {
		m.listViewport.SetYOffset(rowTop)
	} else if rowBottom > viewBottom {
		m.listViewport.SetYOffset(rowBottom - m.listViewport.Height + 1)
	}
}

func matchSeverity(line string, severity int) bool {
	if severity <= 0 {
		return true
	}
	upper := strings.ToUpper(line)
	isErr := strings.Contains(upper, "ERROR") || strings.Contains(upper, "FATAL") || strings.Contains(upper, "PANIC") || strings.Contains(upper, " 500 ") || strings.Contains(upper, "ERR")
	isWarn := strings.Contains(upper, "WARN") || strings.Contains(upper, "WARNING")
	isInfo := strings.Contains(upper, "INFO")
	switch severity {
	case 1: // INFO+
		return isInfo || isWarn || isErr
	case 2: // WARN+
		return isWarn || isErr
	case 3: // ERROR only
		return isErr
	default:
		return true
	}
}

func (m *Model) refreshLogViewportContent() {
	if len(m.logLines) == 0 {
		m.logViewport.SetContent("")
		m.logMatchCount = 0
		m.logMatchIndex = 0
		m.logMatchLineIndices = nil
		return
	}
	query := strings.TrimSpace(m.logSearchQuery)
	var formatted []string
	var matchIndices []int

	if query != "" && m.logRegexSearch {
		if m.logRegexError != "" {
			m.logViewport.SetContent(ui.ErrorStyle.Render(" Invalid regex pattern: " + m.logRegexError))
			m.logMatchCount = 0
			m.logMatchIndex = 0
			m.logMatchLineIndices = nil
			return
		}
		re := m.logCompiledRegex
		if re == nil {
			m.logViewport.SetContent(ui.SubtleStyle.Render(" Enter a regex pattern…"))
			m.logMatchCount = 0
			m.logMatchIndex = 0
			m.logMatchLineIndices = nil
			return
		}
		for _, line := range m.logLines {
			if !matchSeverity(line, m.logSeverityFilter) {
				continue
			}
			if !re.MatchString(line) {
				continue
			}
			matchIndices = append(matchIndices, len(formatted))
			formatted = append(formatted, highlightRegexAndKeywords(line, re))
		}
	} else {
		queryLower := strings.ToLower(query)
		for _, line := range m.logLines {
			if !matchSeverity(line, m.logSeverityFilter) {
				continue
			}
			if queryLower != "" && !strings.Contains(strings.ToLower(line), queryLower) {
				continue
			}
			if queryLower != "" {
				matchIndices = append(matchIndices, len(formatted))
			}
			formatted = append(formatted, highlightLogLine(line, query))
		}
	}

	m.logMatchCount = len(matchIndices)
	m.logMatchLineIndices = matchIndices
	if m.logMatchCount > 0 {
		if m.logMatchIndex <= 0 || m.logMatchIndex > m.logMatchCount {
			m.logMatchIndex = 1
		}
	} else {
		m.logMatchIndex = 0
	}

	if len(formatted) == 0 && (query != "" || m.logSeverityFilter > 0) {
		m.logViewport.SetContent(ui.SubtleStyle.Render(" No logs matching filter"))
		return
	}
	m.logViewport.SetContent(strings.Join(formatted, "\n"))
	if m.logFollow {
		m.logViewport.GotoBottom()
	}
}

var (
	logKeywordRegex = regexp.MustCompile(`(?i)\b(?:ERROR|FATAL|PANIC|ERR|WARNING|WARN|500)\b`)
	ansiSeqRegex    = regexp.MustCompile(`\x1b\[[0-9;]*[a-zA-Z]`)
)

func highlightPlainSegments(line string, replacer func(string) string) string {
	locs := ansiSeqRegex.FindAllStringIndex(line, -1)
	if len(locs) == 0 {
		return replacer(line)
	}
	var sb strings.Builder
	sb.Grow(len(line) + 32)
	prev := 0
	for _, loc := range locs {
		if loc[0] > prev {
			sb.WriteString(replacer(line[prev:loc[0]]))
		}
		sb.WriteString(line[loc[0]:loc[1]])
		prev = loc[1]
	}
	if prev < len(line) {
		sb.WriteString(replacer(line[prev:]))
	}
	return sb.String()
}

func highlightSubstring(s string, sub string, style lipgloss.Style) string {
	if sub == "" {
		return s
	}
	lowerSub := strings.ToLower(sub)
	return highlightPlainSegments(s, func(seg string) string {
		lowerSeg := strings.ToLower(seg)
		if !strings.Contains(lowerSeg, lowerSub) {
			return seg
		}
		var sb strings.Builder
		idx := 0
		subLen := len(lowerSub)
		for {
			i := strings.Index(lowerSeg[idx:], lowerSub)
			if i == -1 {
				sb.WriteString(seg[idx:])
				break
			}
			matchStart := idx + i
			matchEnd := matchStart + subLen
			if matchEnd > len(seg) {
				sb.WriteString(seg[idx:])
				break
			}
			sb.WriteString(seg[idx:matchStart])
			sb.WriteString(style.Render(seg[matchStart:matchEnd]))
			idx = matchEnd
		}
		return sb.String()
	})
}

func highlightKeywords(line string) string {
	return highlightPlainSegments(line, func(seg string) string {
		return logKeywordRegex.ReplaceAllStringFunc(seg, func(match string) string {
			upper := strings.ToUpper(match)
			if upper == "WARN" || upper == "WARNING" {
				return ui.LogWarnKeywordStyle.Render(match)
			}
			return ui.LogErrKeywordStyle.Render(match)
		})
	})
}

func highlightRegexAndKeywords(line string, re *regexp.Regexp) string {
	highlighted := highlightPlainSegments(line, func(seg string) string {
		return re.ReplaceAllStringFunc(seg, func(match string) string {
			return ui.LogMatchStyle.Render(match)
		})
	})
	return highlightKeywords(highlighted)
}

func highlightLogLine(line string, query string) string {
	line = highlightKeywords(line)
	if query != "" {
		line = highlightSubstring(line, query, ui.LogMatchStyle)
	}
	return line
}

func shortID(id string) string {
	if len(id) > 12 {
		return id[:12]
	}
	return id
}

func lookupByContainer[T any](m map[string]T, id, name string) (T, bool) {
	var zero T
	if m == nil {
		return zero, false
	}
	if id != "" {
		if v, ok := m[id]; ok {
			return v, true
		}
		if len(id) > 12 {
			if v, ok := m[id[:12]]; ok {
				return v, true
			}
		}
	}
	if name != "" {
		if v, ok := m[name]; ok {
			return v, true
		}
		if trimmed := strings.TrimPrefix(name, "/"); trimmed != name {
			if v, ok := m[trimmed]; ok {
				return v, true
			}
		}
	}
	return zero, false
}

var _ tea.Model = &Model{}

func (m Model) ActivePanel() Panel { return m.activePanel }
func (m Model) Cursor() int        { return m.cursor }
func (m Model) LogFollow() bool    { return m.logFollow }
func (m *Model) SetCursor(i int)   { m.cursor = i }

func (m *Model) containerByID(id string) *containerItem {
	for i := range m.containers {
		if m.containers[i].ID == id {
			return &m.containers[i]
		}
	}
	return nil
}

func (m *Model) detectPortConflict(c *containerItem) (bool, string, string) {
	if c == nil || c.Ports == "" {
		return false, "", ""
	}
	targetHostPorts := parseHostPorts(c.Ports)
	if len(targetHostPorts) == 0 {
		return false, "", ""
	}

	for _, other := range m.containers {
		if !other.IsRunning() || other.ID == c.ID {
			continue
		}
		otherHostPorts := parseHostPorts(other.Ports)
		for _, p1 := range targetHostPorts {
			for _, p2 := range otherHostPorts {
				if p1 == p2 {
					return true, other.Name, p1
				}
			}
		}
	}
	return false, "", ""
}

func statusRank(item containerItem) int {
	if item.starting {
		return -1
	}
	switch item.Status {
	case domain.StatusRunning:
		return 0
	case domain.StatusPaused:
		return 1
	case domain.StatusCreated:
		return 2
	case domain.StatusExited:
		return 3
	default:
		return 4
	}
}

func sortContainerItems(items []containerItem) {
	sort.SliceStable(items, func(i, j int) bool {
		iRank := statusRank(items[i])
		jRank := statusRank(items[j])
		if iRank != jRank {
			return iRank < jRank
		}
		return strings.ToLower(items[i].Name) < strings.ToLower(items[j].Name)
	})
}

func (m *Model) ApplyStats(statsMap map[string]domain.ContainerStats) {
	for i, c := range m.containers {
		st, ok := lookupByContainer(statsMap, c.ID, c.Name)
		if !ok {
			continue
		}
		m.containers[i].CPU = st.CPU
		if st.MemPerc != "" {
			m.containers[i].Mem = fmt.Sprintf("%s (%s)", st.Mem, st.MemPerc)
		} else {
			m.containers[i].Mem = st.Mem
		}
	}
	// Update stats history
	if m.statsHistory == nil {
		m.statsHistory = make(map[string]*StatsHistory)
	}
	for _, c := range m.containers {
		key := c.ID
		if key == "" {
			key = c.Name
		}
		if key == "" {
			continue
		}
		h, ok := m.statsHistory[key]
		if !ok {
			h = &StatsHistory{}
			m.statsHistory[key] = h
		}
		if cpuVal, ok := ui.ParsePercent(c.CPU); ok {
			h.CPU = append(h.CPU, cpuVal)
			if len(h.CPU) > maxStatsHistoryLen {
				h.CPU = h.CPU[len(h.CPU)-maxStatsHistoryLen:]
			}
		}
		if memVal, ok := ui.ParsePercent(c.Mem); ok {
			h.Mem = append(h.Mem, memVal)
			if len(h.Mem) > maxStatsHistoryLen {
				h.Mem = h.Mem[len(h.Mem)-maxStatsHistoryLen:]
			}
		}
	}
}

func (m *Model) ApplyContainersLoaded(list []domain.Container) {
	m.showSplash = false
	m.splashReady = true
	m.loading = false
	var prevID string
	var prevProj string
	if node := m.selectedNode(); node != nil {
		if node.Type == NodeContainerItem && node.Container != nil {
			prevID = node.Container.ID
		} else if node.Type == NodeProjectHeader {
			prevProj = node.ProjectName
		}
	}

	type prevState struct {
		cpu, mem string
		loading  bool
		starting bool
	}
	prevByKey := make(map[string]prevState, len(m.containers)*2)
	for _, item := range m.containers {
		st := prevState{
			cpu:      item.CPU,
			mem:      item.Mem,
			loading:  item.loading,
			starting: item.starting,
		}
		if item.ID != "" {
			prevByKey[item.ID] = st
			if len(item.ID) > 12 {
				prevByKey[item.ID[:12]] = st
			}
		}
		if item.Name != "" {
			prevByKey[item.Name] = st
			if trimmed := strings.TrimPrefix(item.Name, "/"); trimmed != item.Name {
				prevByKey[trimmed] = st
			}
		}
	}

	activeIDs := make(map[string]bool, len(list)*2)
	items := make([]containerItem, len(list))
	for i, c := range list {
		if c.ID != "" {
			activeIDs[c.ID] = true
			if len(c.ID) > 12 {
				activeIDs[c.ID[:12]] = true
			}
		}
		if c.Name != "" {
			activeIDs[c.Name] = true
		}

		ci := containerItem{Container: c}
		if st, ok := lookupByContainer(prevByKey, c.ID, c.Name); ok {
			if c.IsRunning() {
				ci.CPU = st.cpu
				ci.Mem = st.mem
			}
			ci.loading = st.loading
			if !c.IsRunning() {
				ci.starting = st.starting
			}
		}
		items[i] = ci
	}

	// Prune stale cache entries for removed containers
	for k := range m.statsHistory {
		if !activeIDs[k] {
			delete(m.statsHistory, k)
		}
	}
	for k := range m.inspectDetailsCache {
		if !activeIDs[k] {
			delete(m.inspectDetailsCache, k)
		}
	}
	for k := range m.logClearedView {
		if !activeIDs[k] {
			delete(m.logClearedView, k)
		}
	}

	sortContainerItems(items)
	m.containers = items
	m.invalidateTreeNodes()

	nodes := m.VisibleTreeNodes()
	if prevID != "" {
		for i, n := range nodes {
			if n.Type == NodeContainerItem && n.Container != nil && n.Container.ID == prevID {
				m.cursor = i
				return
			}
		}
	}
	if prevProj != "" {
		for i, n := range nodes {
			if n.Type == NodeProjectHeader && n.ProjectName == prevProj {
				m.cursor = i
				return
			}
		}
	}
	if m.cursor >= len(nodes) {
		m.cursor = max(0, len(nodes)-1)
	}
}

func (m *Model) GetStatsHistory(key string) (cpu []float64, mem []float64) {
	if h, ok := lookupByContainer(m.statsHistory, key, key); ok && h != nil {
		return h.CPU, h.Mem
	}
	return nil, nil
}

func (m *Model) filteredRedisKeys() []string {
	q := strings.ToLower(strings.TrimSpace(m.redisFilterQuery))
	if q == "" {
		return m.redisKeys
	}
	var res []string
	for _, k := range m.redisKeys {
		if strings.Contains(strings.ToLower(k), q) {
			res = append(res, k)
		}
	}
	return res
}

func extractHostPort(portsStr string) string {
	ports := parseHostPorts(portsStr)
	if len(ports) > 0 {
		return ports[0]
	}
	return ""
}

var sensitiveKeyPatterns = []string{
	"KEY", "SECRET", "PASSWORD", "PASSWD", "TOKEN", "CREDENTIAL",
	"PASS", "PRIVATE", "AUTH", "JWT", "BEARER", "DSN",
	"DATABASE_URL", "REDIS_URL", "CONN_STR", "CONNECTION_STRING",
}

func isSensitiveKey(key string) bool {
	upper := strings.ToUpper(key)
	for _, pattern := range sensitiveKeyPatterns {
		if strings.Contains(upper, pattern) {
			return true
		}
	}
	return false
}

func maskValue(value string) string {
	runes := []rune(value)
	if len(runes) <= 4 {
		return "••••••••"
	}
	return string(runes[:2]) + "••••••" + string(runes[len(runes)-2:])
}
