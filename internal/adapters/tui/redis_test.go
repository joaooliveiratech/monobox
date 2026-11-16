package tui

import (
	"context"
	"io"
	"os/exec"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

type mockRedisProvider struct {
	containers []domain.Container
	keys       []string
	keysErr    error
	delErr     error
	flushErr   error
	delCalls   []string
	flushCalls int
}

func (m *mockRedisProvider) EngineName() domain.Engine { return domain.EngineDocker }
func (m *mockRedisProvider) List() ([]domain.Container, error) {
	return m.containers, nil
}
func (m *mockRedisProvider) Stats() (map[string]domain.ContainerStats, error) { return nil, nil }
func (m *mockRedisProvider) ClearLogs(string) error                          { return nil }
func (m *mockRedisProvider) Start(string) error                             { return nil }
func (m *mockRedisProvider) Stop(string) error                              { return nil }
func (m *mockRedisProvider) Restart(string) error                           { return nil }
func (m *mockRedisProvider) Pause(string) error                             { return nil }
func (m *mockRedisProvider) Unpause(string) error                           { return nil }
func (m *mockRedisProvider) Remove(string, bool) error                     { return nil }
func (m *mockRedisProvider) Inspect(string) (string, error)                 { return "{}", nil }
func (m *mockRedisProvider) ExecCmd(string) *exec.Cmd                       { return exec.Command("echo", "test") }
func (m *mockRedisProvider) Logs(_ context.Context, _ string, _ int, _ bool, _ bool) (io.ReadCloser, error) {
	return nil, nil
}
func (m *mockRedisProvider) SystemPrune(_ bool) (string, error) { return "reclaimed", nil }
func (m *mockRedisProvider) ComposeUp(_ string) error           { return nil }
func (m *mockRedisProvider) ComposeDown(_ string) error         { return nil }

func (m *mockRedisProvider) RedisKeys(id string) ([]string, error) {
	if m.keysErr != nil {
		return nil, m.keysErr
	}
	return m.keys, nil
}

func (m *mockRedisProvider) RedisDeleteKey(id, key string) error {
	m.delCalls = append(m.delCalls, key)
	if m.delErr != nil {
		return m.delErr
	}
	// remove from keys
	var remaining []string
	for _, k := range m.keys {
		if k != key {
			remaining = append(remaining, k)
		}
	}
	m.keys = remaining
	return nil
}

func (m *mockRedisProvider) RedisFlushDB(id string) error {
	m.flushCalls++
	if m.flushErr != nil {
		return m.flushErr
	}
	m.keys = nil
	return nil
}

func TestContainer_IsRedis(t *testing.T) {
	tests := []struct {
		name      string
		container domain.Container
		want      bool
	}{
		{
			name: "redis in image",
			container: domain.Container{
				Name:  "my-cache",
				Image: "redis:7-alpine",
			},
			want: true,
		},
		{
			name: "redis in name",
			container: domain.Container{
				Name:  "production-redis",
				Image: "custom-cache:latest",
			},
			want: true,
		},
		{
			name: "port 6379",
			container: domain.Container{
				Name:  "keyval",
				Image: "valkey:latest",
				Ports: "0.0.0.0:6379->6379/tcp",
			},
			want: true,
		},
		{
			name: "redis in labels",
			container: domain.Container{
				Name:   "app-cache",
				Image:  "custom:latest",
				Labels: map[string]string{"service": "redis-broker"},
			},
			want: true,
		},
		{
			name: "non-redis container (postgres)",
			container: domain.Container{
				Name:  "postgres-db",
				Image: "postgres:16",
				Ports: "5432/tcp",
			},
			want: false,
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := tt.container.IsRedis()
			if got != tt.want {
				t.Errorf("IsRedis() = %v, want %v", got, tt.want)
			}
		})
	}
}

func TestRedisModal_OpenOnlyOnRunningRedis(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "c-pg",
				Name:   "postgres",
				Image:  "postgres:16",
				Status: domain.StatusRunning,
			},
			{
				ID:     "c-stopped-redis",
				Name:   "redis-stopped",
				Image:  "redis:7",
				Status: domain.StatusExited,
			},
			{
				ID:     "c-running-redis",
				Name:   "redis-running",
				Image:  "redis:7",
				Status: domain.StatusRunning,
			},
		},
		keys: []string{"session:1", "session:2", "user:42"},
	}

	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 120
	m.height = 40
	m.ApplyContainersLoaded(provider.containers)

	// 1. Cursor on postgres (index 0) - press 'K'
	m.cursor = 0
	cmd := m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'K'}})
	if cmd != nil {
		t.Errorf("expected nil cmd for non-redis container")
	}
	if m.showRedisModal {
		t.Errorf("expected showRedisModal to be false for non-redis container")
	}
	if !strings.Contains(m.statusMsg, "not a Redis instance") {
		t.Errorf("expected status msg about not a redis instance, got: %q", m.statusMsg)
	}

	// 2. Cursor on stopped redis (index 2 or find index)
	for i, n := range m.VisibleTreeNodes() {
		if n.Container != nil && n.Container.ID == "c-stopped-redis" {
			m.cursor = i
			break
		}
	}
	cmd = m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'K'}})
	if cmd != nil {
		t.Errorf("expected nil cmd for stopped container")
	}
	if m.showRedisModal {
		t.Errorf("expected showRedisModal to be false for stopped redis container")
	}
	if !strings.Contains(m.statusMsg, "must be running") {
		t.Errorf("expected status msg about must be running, got: %q", m.statusMsg)
	}

	// 3. Cursor on running redis
	for i, n := range m.VisibleTreeNodes() {
		if n.Container != nil && n.Container.ID == "c-running-redis" {
			m.cursor = i
			break
		}
	}
	cmd = m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'K'}})
	if cmd == nil {
		t.Fatalf("expected non-nil cmd when opening redis modal")
	}
	if !m.showRedisModal {
		t.Fatalf("expected showRedisModal to be true")
	}
	if !m.redisLoading {
		t.Errorf("expected redisLoading to be true")
	}

	// Execute load keys command
	msg := cmd()
	loadedMsg, ok := msg.(redisKeysLoadedMsg)
	if !ok {
		t.Fatalf("expected redisKeysLoadedMsg, got %T", msg)
	}
	if len(loadedMsg.keys) != 3 {
		t.Errorf("expected 3 keys, got %d", len(loadedMsg.keys))
	}

	// Update model with loaded keys
	m.Update(loadedMsg)
	if m.redisLoading {
		t.Errorf("expected redisLoading to be false after loaded")
	}
	if len(m.redisKeys) != 3 {
		t.Errorf("expected 3 keys in model, got %d", len(m.redisKeys))
	}

	// Check view contains Redis Keys modal
	view := m.View()
	if !strings.Contains(view, "REDIS KEYS") {
		t.Errorf("expected view to contain 'REDIS KEYS', got:\n%s", view)
	}
	if !strings.Contains(view, "session:1") {
		t.Errorf("expected view to display 'session:1', got:\n%s", view)
	}
}

func TestRedisModal_KeyNavigationAndFilter(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "r1",
				Name:   "redis-app",
				Image:  "redis:7",
				Status: domain.StatusRunning,
			},
		},
		keys: []string{"auth:token:1", "auth:token:2", "cache:home", "cache:user", "metric:cpu"},
	}

	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.showRedisModal = true
	m.redisContainerID = "r1"
	m.redisKeys = provider.keys
	m.redisCursor = 0

	// Navigate down
	m.handleKeys(tea.KeyMsg{Type: tea.KeyDown})
	if m.redisCursor != 1 {
		t.Errorf("expected cursor 1 after Down, got %d", m.redisCursor)
	}
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'j'}})
	if m.redisCursor != 2 {
		t.Errorf("expected cursor 2 after j, got %d", m.redisCursor)
	}

	// Filter keys
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'/'}})
	if !m.redisFiltering {
		t.Fatalf("expected redisFiltering to be true after '/'")
	}

	// Type "auth" into filter
	for _, r := range "auth" {
		m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}})
	}
	if m.redisFilterQuery != "auth" {
		t.Errorf("expected filter query 'auth', got %q", m.redisFilterQuery)
	}
	filtered := m.filteredRedisKeys()
	if len(filtered) != 2 {
		t.Errorf("expected 2 filtered keys for 'auth', got %d", len(filtered))
	}

	// Exit filter with Enter
	m.handleKeys(tea.KeyMsg{Type: tea.KeyEnter})
	if m.redisFiltering {
		t.Errorf("expected redisFiltering to be false after Enter")
	}
	if m.redisFilterQuery != "auth" {
		t.Errorf("expected filter query to remain 'auth', got %q", m.redisFilterQuery)
	}

	// Clear filter with Esc
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'/'}})
	m.handleKeys(tea.KeyMsg{Type: tea.KeyEsc})
	if m.redisFilterQuery != "" {
		t.Errorf("expected filter query to be cleared after Esc, got %q", m.redisFilterQuery)
	}
}

func TestRedisModal_DeleteKeyWithConfirmation(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "r1",
				Name:   "redis-app",
				Image:  "redis:7",
				Status: domain.StatusRunning,
			},
		},
		keys: []string{"key-to-delete", "keep-me"},
	}

	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.showRedisModal = true
	m.redisContainerID = "r1"
	m.redisKeys = provider.keys
	m.redisCursor = 0

	// 1. Press 'd' to trigger delete confirmation
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'d'}})
	if !m.confirmRedisDelete {
		t.Fatalf("expected confirmRedisDelete to be true after pressing 'd'")
	}
	if m.redisKeyToDelete != "key-to-delete" {
		t.Errorf("expected key to delete to be 'key-to-delete', got %q", m.redisKeyToDelete)
	}

	// Modal view should show confirmation
	modalView := m.View()
	if !strings.Contains(modalView, "DELETE REDIS KEY") {
		t.Errorf("expected view to show 'DELETE REDIS KEY' prompt, got:\n%s", modalView)
	}

	// 2. Cancel with 'n'
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'n'}})
	if m.confirmRedisDelete {
		t.Errorf("expected confirmRedisDelete to be false after cancel")
	}
	if len(provider.delCalls) != 0 {
		t.Errorf("expected 0 delete calls after cancel, got %d", len(provider.delCalls))
	}

	// 3. Press 'd' again and confirm with 'y'
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'d'}})
	cmd := m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'y'}})
	if cmd == nil {
		t.Fatalf("expected non-nil cmd after confirming delete")
	}
	if m.confirmRedisDelete {
		t.Errorf("expected confirmRedisDelete to be reset to false")
	}

	// Execute delete cmd
	msg := cmd()
	delMsg, ok := msg.(redisKeyDeletedMsg)
	if !ok {
		t.Fatalf("expected redisKeyDeletedMsg, got %T", msg)
	}
	if delMsg.key != "key-to-delete" {
		t.Errorf("expected deleted key 'key-to-delete', got %q", delMsg.key)
	}

	// Pass message to Update
	nextCmd := m.handleRedisKeyDeleted(delMsg)
	if nextCmd == nil {
		t.Fatalf("expected nextCmd to reload keys after delete")
	}
	if len(provider.delCalls) != 1 || provider.delCalls[0] != "key-to-delete" {
		t.Errorf("expected provider delete call for 'key-to-delete', got %v", provider.delCalls)
	}
}

func TestRedisModal_FlushAllWithConfirmation(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "r1",
				Name:   "redis-app",
				Image:  "redis:7",
				Status: domain.StatusRunning,
			},
		},
		keys: []string{"key1", "key2", "key3"},
	}

	m := NewModel(provider, "docker")
	m.showSplash = false
	m.width = 100
	m.height = 30
	m.ApplyContainersLoaded(provider.containers)
	m.showRedisModal = true
	m.redisContainerID = "r1"
	m.redisKeys = provider.keys

	// 1. Press 'X' to trigger flush confirmation
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'X'}})
	if !m.confirmRedisFlush {
		t.Fatalf("expected confirmRedisFlush to be true after pressing 'X'")
	}

	// Modal view should show flush confirmation
	modalView := m.View()
	if !strings.Contains(modalView, "FLUSH ALL REDIS KEYS") {
		t.Errorf("expected view to show 'FLUSH ALL REDIS KEYS' prompt, got:\n%s", modalView)
	}

	// 2. Cancel with Esc
	m.handleKeys(tea.KeyMsg{Type: tea.KeyEsc})
	if m.confirmRedisFlush {
		t.Errorf("expected confirmRedisFlush to be false after cancel")
	}
	if provider.flushCalls != 0 {
		t.Errorf("expected 0 flush calls after cancel")
	}

	// 3. Press 'X' and confirm with 'y'
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'X'}})
	cmd := m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'y'}})
	if cmd == nil {
		t.Fatalf("expected non-nil cmd after confirming flush")
	}

	// Execute flush cmd
	msg := cmd()
	flushMsg, ok := msg.(redisFlushDoneMsg)
	if !ok {
		t.Fatalf("expected redisFlushDoneMsg, got %T", msg)
	}
	if flushMsg.err != nil {
		t.Fatalf("unexpected flush error: %v", flushMsg.err)
	}

	// Pass message to Update
	nextCmd := m.handleRedisFlushDone(flushMsg)
	if nextCmd == nil {
		t.Fatalf("expected reload keys cmd after flush")
	}
	if provider.flushCalls != 1 {
		t.Errorf("expected 1 flush call, got %d", provider.flushCalls)
	}
}

func TestRedisModal_Close(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "r1",
				Name:   "redis-app",
				Image:  "redis:7",
				Status: domain.StatusRunning,
			},
		},
		keys: []string{"k1"},
	}

	m := NewModel(provider, "docker")
	m.showSplash = false
	m.showRedisModal = true
	m.redisContainerID = "r1"
	m.redisKeys = provider.keys

	// Close with esc
	m.handleKeys(tea.KeyMsg{Type: tea.KeyEsc})
	if m.showRedisModal {
		t.Errorf("expected showRedisModal to be false after esc")
	}

	// Open and close with 'q'
	m.showRedisModal = true
	m.handleKeys(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'q'}})
	if m.showRedisModal {
		t.Errorf("expected showRedisModal to be false after q")
	}
}

func TestRedisDetailShortcutDisplayed(t *testing.T) {
	provider := &mockRedisProvider{
		containers: []domain.Container{
			{
				ID:     "r1",
				Name:   "my-redis",
				Image:  "redis:alpine",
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

	panel := m.renderDetailPanel(50, 20)
	if !strings.Contains(panel, "[K]") || !strings.Contains(panel, "redis keys") {
		t.Errorf("expected detail panel to show '[K] redis keys' shortcut, got:\n%s", panel)
	}
}
