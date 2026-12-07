package tui

import (
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

func TestEnvModal_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "c-app",
				Name:   "app-prod",
				Status: domain.StatusRunning,
			},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 0

	// Set inspect cache with environment variables
	m.inspectDetailsCache["c-app"] = &domain.ContainerInspectDetails{
		Env: []string{
			"PORT=8080",
			"API_KEY=supersecretkey123456",
			"NODE_ENV=production",
		},
	}

	m.showEnvModal = true

	// Render view: secrets should be masked by default
	view := m.renderCenteredModal(m.renderEnvModal())
	if !strings.Contains(view, "Environment Variables — app-prod") {
		t.Errorf("expected view to have title, got:\n%s", view)
	}
	if !strings.Contains(view, "PORT") || !strings.Contains(view, "8080") {
		t.Errorf("expected PORT=8080 in view, got:\n%s", view)
	}
	if strings.Contains(view, "supersecretkey123456") {
		t.Errorf("expected API_KEY to be masked by default, got raw secret in view:\n%s", view)
	}
	if !strings.Contains(view, "🔒") {
		t.Errorf("expected lock icon for masked secret, got:\n%s", view)
	}

	// Toggle secrets revealing with 'm'
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'m'}})
	if m.envMaskSecrets {
		t.Errorf("expected envMaskSecrets to be false after pressing 'm'")
	}
	viewUnmasked := m.renderCenteredModal(m.renderEnvModal())
	if !strings.Contains(viewUnmasked, "supersecretkey123456") {
		t.Errorf("expected revealed secret after pressing 'm', got:\n%s", viewUnmasked)
	}

	// Scroll navigation
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyDown})
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyUp})
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyPgDown})
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyPgUp})

	// Close with esc
	m.handleEnvModalKeys(tea.KeyMsg{Type: tea.KeyEsc})
	if m.showEnvModal {
		t.Errorf("expected showEnvModal to be false after esc")
	}
}

func TestHealthModal_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "c-health",
				Name:   "healthy-service",
				Status: domain.StatusRunning,
			},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 0

	m.inspectDetailsCache["c-health"] = &domain.ContainerInspectDetails{
		Health: &domain.HealthDetail{
			Status:        domain.HealthHealthy,
			FailingStreak: 0,
			Log: []domain.HealthLogEntry{
				{
					Start:    "2026-10-02T10:00:00Z",
					End:      "2026-10-02T10:00:01Z",
					ExitCode: 0,
					Output:   "HTTP 200 OK",
				},
				{
					Start:    "2026-10-02T10:00:10Z",
					End:      "2026-10-02T10:00:11Z",
					ExitCode: 1,
					Output:   "Connection refused",
				},
			},
		},
	}

	m.showHealthModal = true
	view := m.renderCenteredModal(m.renderHealthModal())
	if !strings.Contains(view, "Healthcheck Logs — healthy-service") {
		t.Errorf("expected health modal title, got:\n%s", view)
	}
	if !strings.Contains(view, "HEALTHY") {
		t.Errorf("expected HEALTHY badge, got:\n%s", view)
	}
	if !strings.Contains(view, "HTTP 200 OK") || !strings.Contains(view, "Connection refused") {
		t.Errorf("expected probe log outputs in view, got:\n%s", view)
	}

	// Navigation & close
	m.handleHealthModalKeys(tea.KeyMsg{Type: tea.KeyDown})
	m.handleHealthModalKeys(tea.KeyMsg{Type: tea.KeyUp})
	m.handleHealthModalKeys(tea.KeyMsg{Type: tea.KeyPgDown})
	m.handleHealthModalKeys(tea.KeyMsg{Type: tea.KeyPgUp})
	m.handleHealthModalKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'q'}})
	if m.showHealthModal {
		t.Errorf("expected showHealthModal to be false after 'q'")
	}
}

func TestGraphModal_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "c-graph",
				Name:   "graph-app",
				Status: domain.StatusRunning,
				CPU:    "25.5%",
				Mem:    "128MiB (15.2%)",
			},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 0

	m.statsHistory["c-graph"] = &StatsHistory{
		CPU: []float64{10.0, 20.0, 30.0, 25.5},
		Mem: []float64{12.0, 14.0, 15.0, 15.2},
	}

	m.showGraphModal = true
	view := m.renderCenteredModal(m.renderGraphModal())
	if !strings.Contains(view, "Historical Metrics Graph — graph-app") {
		t.Errorf("expected graph title in view, got:\n%s", view)
	}
	if !strings.Contains(view, "CPU UTILIZATION") || !strings.Contains(view, "MEMORY UTILIZATION") {
		t.Errorf("expected CPU and Memory sections in graph view, got:\n%s", view)
	}

	// Navigation & close
	m.handleGraphModalKeys(tea.KeyMsg{Type: tea.KeyDown})
	m.handleGraphModalKeys(tea.KeyMsg{Type: tea.KeyUp})
	m.handleGraphModalKeys(tea.KeyMsg{Type: tea.KeyPgDown})
	m.handleGraphModalKeys(tea.KeyMsg{Type: tea.KeyPgUp})
	m.handleGraphModalKeys(tea.KeyMsg{Type: tea.KeyEsc})
	if m.showGraphModal {
		t.Errorf("expected showGraphModal to be false after Esc")
	}
}

func TestInspectModal_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "c-insp",
				Name:   "inspect-container",
				Status: domain.StatusRunning,
			},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 0

	m.showInspect = true
	m.inspectContent = `{"ID":"c-insp","Name":"inspect-container"}`
	m.inspectViewport.SetContent(m.inspectContent)

	view := m.renderCenteredModal(m.renderInspectModal())
	if !strings.Contains(view, "Inspect — inspect-container") {
		t.Errorf("expected inspect modal title, got:\n%s", view)
	}

	// Keys navigation
	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyDown})
	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyUp})
	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyPgDown})
	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyPgUp})
	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'q'}})
	if m.showInspect {
		t.Errorf("expected showInspect to be false after 'q'")
	}
}

func TestThemeMenuModal_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30

	m.showThemeMenu = true
	m.initialTheme = "Tokyo Night"
	m.themeCursor = 0

	view := m.renderCenteredModal(m.renderThemeMenuModal())
	if !strings.Contains(view, "Select Theme") {
		t.Errorf("expected theme modal title, got:\n%s", view)
	}

	// Navigate down and up
	m.handleThemeMenuKeys(tea.KeyMsg{Type: tea.KeyDown})
	if m.themeCursor != 1 {
		t.Errorf("expected cursor 1 after Down, got %d", m.themeCursor)
	}
	m.handleThemeMenuKeys(tea.KeyMsg{Type: tea.KeyUp})
	if m.themeCursor != 0 {
		t.Errorf("expected cursor 0 after Up, got %d", m.themeCursor)
	}

	// Press Enter to select theme
	m.handleThemeMenuKeys(tea.KeyMsg{Type: tea.KeyEnter})
	if m.showThemeMenu {
		t.Errorf("expected theme menu to close after Enter")
	}
}

func TestClearLogsConfirmation_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{ID: "c1", Name: "app1", Status: domain.StatusRunning},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 0

	m.confirmClearLogs = true
	view := m.renderClearLogsConfirmation()
	if !strings.Contains(view, "Clear logs?") {
		t.Errorf("expected 'Clear logs?' in view, got: %s", view)
	}

	// Cancel with 'n'
	m.handleClearLogsConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'n'}})
	if m.confirmClearLogs {
		t.Errorf("expected confirmClearLogs to be false after 'n'")
	}

	// Confirm with 'y'
	m.confirmClearLogs = true
	cmd := m.handleClearLogsConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'y'}})
	if cmd == nil {
		t.Errorf("expected non-nil cmd after confirming clear logs")
	}
	if m.confirmClearLogs {
		t.Errorf("expected confirmClearLogs to be false after 'y'")
	}
}

func TestBatchConfirmation_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{ID: "c1", Name: "web", ComposeProject: "my-stack", Status: domain.StatusRunning},
			{ID: "c2", Name: "db", ComposeProject: "my-stack", Status: domain.StatusRunning},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.ApplyContainersLoaded(provider.containers)

	m.confirmBatchAction = "batch_restart"
	m.batchProjectName = "my-stack"

	view := m.renderBatchConfirmation()
	if !strings.Contains(view, "Restart all containers in 'my-stack'?") {
		t.Errorf("expected batch message, got: %s", view)
	}

	// Cancel with 'n'
	m.handleBatchConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'n'}})
	if m.confirmBatchAction != "" || m.batchProjectName != "" {
		t.Errorf("expected batch action to be cancelled")
	}

	// Confirm with 'y'
	m.confirmBatchAction = "batch_restart"
	m.batchProjectName = "my-stack"
	cmd := m.handleBatchConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'y'}})
	if cmd == nil {
		t.Errorf("expected non-nil cmd after confirming batch action")
	}
}

func TestPortConflictConfirmation_ViewAndKeys(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{ID: "c1", Name: "web1", Status: domain.StatusRunning, Ports: "8080->80/tcp"},
			{ID: "c2", Name: "web2", Status: domain.StatusExited, Ports: "8080->80/tcp"},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.ApplyContainersLoaded(provider.containers)

	m.confirmPortConflict = true
	m.conflictingPort = "8080"
	m.conflictingContainer = "web1"
	m.pendingStartTarget = "c2"

	view := m.renderPortConflictModal()
	if !strings.Contains(view, "PORT CONFLICT DETECTED") {
		t.Errorf("expected port conflict title in view, got: %s", view)
	}

	// Cancel with 'n'
	m.handlePortConflictConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'n'}})
	if m.confirmPortConflict {
		t.Errorf("expected confirmPortConflict to be false after 'n'")
	}

	// Confirm with 'y'
	m.confirmPortConflict = true
	m.pendingStartTarget = "c2"
	cmd := m.handlePortConflictConfirmation(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'y'}})
	if cmd == nil {
		t.Errorf("expected non-nil cmd after confirming start anyway")
	}
}

func TestFormatRecentLogLine(t *testing.T) {
	jsonLog := `{"timestamp":"2026-10-02T12:00:00Z","level":"error","message":"database failed"}`
	formatted := formatRecentLogLine(jsonLog)
	if !strings.Contains(formatted, "ERR") || !strings.Contains(formatted, "database failed") {
		t.Errorf("expected formatted JSON log line, got: %s", formatted)
	}

	plainWarn := "WARN: low memory warning"
	formattedWarn := formatRecentLogLine(plainWarn)
	if !strings.Contains(formattedWarn, "WARN") {
		t.Errorf("expected formatted warn line, got: %s", formattedWarn)
	}

	plainErr := "ERROR: connection lost"
	formattedErr := formatRecentLogLine(plainErr)
	if !strings.Contains(formattedErr, "ERROR") {
		t.Errorf("expected formatted error line, got: %s", formattedErr)
	}
}

func TestGraphModalOpensWithMKeyWithoutShadowingTop(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{ID: "c1", Name: "app1", Status: domain.StatusRunning},
			{ID: "c2", Name: "app2", Status: domain.StatusRunning},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.ApplyContainersLoaded(provider.containers)
	m.cursor = 1

	// 'g' jumps to top
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'g'}})
	if m.cursor != 0 || m.showGraphModal {
		t.Fatalf("expected 'g' to jump to top (cursor=0, showGraphModal=false), got cursor=%d showGraph=%v", m.cursor, m.showGraphModal)
	}

	// 'M' opens metrics graph modal
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'M'}})
	if !m.showGraphModal {
		t.Fatal("expected 'M' to open metrics graph modal")
	}

	// 'M' closes metrics graph modal
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'M'}})
	if m.showGraphModal {
		t.Fatal("expected 'M' to close metrics graph modal")
	}
}

func TestInspectBackgroundDoesNotOpenInspectModal(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{ID: "c1", Name: "app1", Status: domain.StatusRunning},
		},
	}
	m := NewModel(provider, "docker")
	m.showSplash = false
	m.ApplyContainersLoaded(provider.containers)

	m.handleInspectDone(inspectDoneMsg{
		containerID: "c1",
		content:     `[{"Config":{"Env":["FOO=bar"]}}]`,
		purpose:     inspectPurposeBackground,
	})
	if m.showInspect {
		t.Fatal("background inspect must not open inspect modal")
	}
	if m.inspectDetailsCache["c1"] == nil || len(m.inspectDetailsCache["c1"].Env) != 1 {
		t.Fatal("expected background inspect to populate inspectDetailsCache")
	}

	// Modal inspect opens in structured Details mode and Tab switches to Raw JSON
	m.handleInspectDone(inspectDoneMsg{
		containerID: "c1",
		content:     `[{"Config":{"Image":"nginx:latest","Env":["FOO=bar"]}}]`,
		purpose:     inspectPurposeModal,
	})
	if !m.showInspect || m.inspectRawMode {
		t.Fatalf("expected showInspect=true and inspectRawMode=false, got show=%v raw=%v", m.showInspect, m.inspectRawMode)
	}
	if !strings.Contains(m.inspectViewport.View(), "OVERVIEW") {
		t.Errorf("expected structured details view, got:\n%s", m.inspectViewport.View())
	}

	m.handleInspectKeys(tea.KeyMsg{Type: tea.KeyTab})
	if !m.inspectRawMode {
		t.Fatal("expected Tab to switch to raw JSON mode")
	}
}

func TestSensitiveKeyDetectionAndUTF8Masking(t *testing.T) {
	sensitive := []string{"PASSWORD", "DB_PASSWORD", "SECRET", "JWT_TOKEN", "DATABASE_URL", "API_KEY", "AUTH_HEADER"}
	for _, k := range sensitive {
		if !isSensitiveKey(k) {
			t.Errorf("expected %q to be detected as sensitive", k)
		}
	}
	if isSensitiveKey("PORT") || isSensitiveKey("NODE_ENV") {
		t.Error("non-sensitive keys falsely flagged")
	}
	masked := maskValue("sécrêtValue123")
	if !strings.HasPrefix(masked, "sé") || !strings.HasSuffix(masked, "23") {
		t.Errorf("expected UTF-8 safe masking, got %q", masked)
	}
}
