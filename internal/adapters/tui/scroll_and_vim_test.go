package tui

import (
	"fmt"
	"testing"
	"time"

	"github.com/charmbracelet/bubbles/viewport"
	tea "github.com/charmbracelet/bubbletea"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

func createTestModelWithContainers(n int) *Model {
	val := NewModel(nil, "docker")
	m := &val
	m.width = 100
	m.height = 40
	m.showSplash = false

	var list []domain.Container
	for i := 0; i < n; i++ {
		list = append(list, domain.Container{
			ID:     fmt.Sprintf("c-%d", i),
			Name:   fmt.Sprintf("container-%d", i),
			Image:  "test:latest",
			Status: domain.StatusRunning,
		})
	}
	m.ApplyContainersLoaded(list)
	m.cursor = 0
	return m
}

func TestMouseScrollOneItemPerNotch(t *testing.T) {
	m := createTestModelWithContainers(10)

	if m.cursor != 0 {
		t.Fatalf("expected initial cursor 0, got %d", m.cursor)
	}

	// 1. Mouse wheel down (Press event) -> cursor moves exactly +1
	m.handleMouse(tea.MouseMsg{
		Button: tea.MouseButtonWheelDown,
		Action: tea.MouseActionPress,
	})
	if m.cursor != 1 {
		t.Errorf("expected cursor 1 after wheel down, got %d", m.cursor)
	}

	// 2. Mouse wheel release event MUST be ignored (should NOT advance cursor)
	m.handleMouse(tea.MouseMsg{
		Button: tea.MouseButtonWheelDown,
		Action: tea.MouseActionRelease,
	})
	if m.cursor != 1 {
		t.Errorf("expected cursor to remain 1 after wheel release event, got %d", m.cursor)
	}

	// 3. Rapid fire within debounce window MUST be ignored
	m.handleMouse(tea.MouseMsg{
		Button: tea.MouseButtonWheelDown,
		Action: tea.MouseActionPress,
	})
	if m.cursor != 1 {
		t.Errorf("expected cursor to remain 1 due to debounce, got %d", m.cursor)
	}

	// 4. After debounce elapsed, wheel down advances by 1
	time.Sleep(100 * time.Millisecond)
	m.handleMouse(tea.MouseMsg{
		Button: tea.MouseButtonWheelDown,
		Action: tea.MouseActionPress,
	})
	if m.cursor != 2 {
		t.Errorf("expected cursor 2 after debounce elapsed, got %d", m.cursor)
	}

	// 5. Wheel up advances cursor up by exactly 1
	time.Sleep(100 * time.Millisecond)
	m.handleMouse(tea.MouseMsg{
		Button: tea.MouseButtonWheelUp,
		Action: tea.MouseActionPress,
	})
	if m.cursor != 1 {
		t.Errorf("expected cursor 1 after wheel up, got %d", m.cursor)
	}
}

func TestVimKeysNavigation(t *testing.T) {
	m := createTestModelWithContainers(20)

	if m.cursor != 0 {
		t.Fatalf("expected initial cursor 0, got %d", m.cursor)
	}

	// ctrl+d (HalfPageDown): jumps 5 items down
	m.Update(tea.KeyMsg{Type: tea.KeyCtrlD})
	if m.cursor != 5 {
		t.Errorf("expected cursor 5 after ctrl+d, got %d", m.cursor)
	}

	// ctrl+d again: jumps to 10
	m.Update(tea.KeyMsg{Type: tea.KeyCtrlD})
	if m.cursor != 10 {
		t.Errorf("expected cursor 10 after second ctrl+d, got %d", m.cursor)
	}

	// ctrl+u (HalfPageUp): jumps 5 items up
	m.Update(tea.KeyMsg{Type: tea.KeyCtrlU})
	if m.cursor != 5 {
		t.Errorf("expected cursor 5 after ctrl+u, got %d", m.cursor)
	}

	// G (End): jumps to last item (index 19)
	m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'G'}})
	if m.cursor != 19 {
		t.Errorf("expected cursor 19 after G, got %d", m.cursor)
	}

	// g (Top): jumps to first item (index 0)
	m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'g'}})
	if m.cursor != 0 {
		t.Errorf("expected cursor 0 after g, got %d", m.cursor)
	}
}

func TestCtrlPTogglesHelp(t *testing.T) {
	m := createTestModelWithContainers(5)

	if m.showHelp {
		t.Fatal("expected showHelp false initially")
	}

	// ctrl+p opens help
	m.Update(tea.KeyMsg{Type: tea.KeyCtrlP})
	if !m.showHelp {
		t.Errorf("expected showHelp true after ctrl+p")
	}

	// esc closes help
	m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	if m.showHelp {
		t.Errorf("expected showHelp false after esc")
	}
}

func TestOpenBrowserCmdPortValidation(t *testing.T) {
	invalidPorts := []string{"", "abc", "-1", "0", "65536", "99999", "80; rm -rf /"}
	for _, port := range invalidPorts {
		cmd := openBrowserCmd(port)
		if cmd == nil {
			t.Fatalf("expected non-nil tea.Cmd for port %q", port)
		}
		msg := cmd()
		if msg != nil {
			t.Errorf("expected nil msg for invalid port %q, got %v", port, msg)
		}
	}
}

func TestMouseScrollAllModalsUniform(t *testing.T) {
	m := createTestModelWithContainers(5)
	lines := "line 0\nline 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9"

	// 1. Help Modal
	m.showHelp = true
	m.helpViewport = viewport.New(80, 5)
	m.helpViewport.SetContent(lines)
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.helpViewport.YOffset != 1 {
		t.Errorf("expected helpViewport YOffset 1 after wheel down, got %d", m.helpViewport.YOffset)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.helpViewport.YOffset != 0 {
		t.Errorf("expected helpViewport YOffset 0 after wheel up, got %d", m.helpViewport.YOffset)
	}
	m.showHelp = false

	// 2. Inspect Modal
	m.showInspect = true
	m.inspectViewport = viewport.New(80, 5)
	m.inspectViewport.SetContent(lines)
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.inspectViewport.YOffset != 1 {
		t.Errorf("expected inspectViewport YOffset 1 after wheel down, got %d", m.inspectViewport.YOffset)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.inspectViewport.YOffset != 0 {
		t.Errorf("expected inspectViewport YOffset 0 after wheel up, got %d", m.inspectViewport.YOffset)
	}
	m.showInspect = false

	// 3. Env Modal
	m.showEnvModal = true
	m.envViewport = viewport.New(80, 5)
	m.envViewport.SetContent(lines)
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.envViewport.YOffset != 1 {
		t.Errorf("expected envViewport YOffset 1 after wheel down, got %d", m.envViewport.YOffset)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.envViewport.YOffset != 0 {
		t.Errorf("expected envViewport YOffset 0 after wheel up, got %d", m.envViewport.YOffset)
	}
	m.showEnvModal = false

	// 4. Health Modal
	m.showHealthModal = true
	m.healthViewport = viewport.New(80, 5)
	m.healthViewport.SetContent(lines)
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.healthViewport.YOffset != 1 {
		t.Errorf("expected healthViewport YOffset 1 after wheel down, got %d", m.healthViewport.YOffset)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.healthViewport.YOffset != 0 {
		t.Errorf("expected healthViewport YOffset 0 after wheel up, got %d", m.healthViewport.YOffset)
	}
	m.showHealthModal = false

	// 5. Graph Modal
	m.showGraphModal = true
	m.graphViewport = viewport.New(80, 5)
	m.graphViewport.SetContent(lines)
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.graphViewport.YOffset != 1 {
		t.Errorf("expected graphViewport YOffset 1 after wheel down, got %d", m.graphViewport.YOffset)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.graphViewport.YOffset != 0 {
		t.Errorf("expected graphViewport YOffset 0 after wheel up, got %d", m.graphViewport.YOffset)
	}
	m.showGraphModal = false

	// 6. Theme Menu Modal
	m.showThemeMenu = true
	m.themeCursor = 0
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.themeCursor != 1 {
		t.Errorf("expected themeCursor 1 after wheel down, got %d", m.themeCursor)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.themeCursor != 0 {
		t.Errorf("expected themeCursor 0 after wheel up, got %d", m.themeCursor)
	}
	m.showThemeMenu = false

	// 7. Settings Modal
	m.showSettingsModal = true
	m.settingsCursor = 0
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.settingsCursor != 1 {
		t.Errorf("expected settingsCursor 1 after wheel down, got %d", m.settingsCursor)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.settingsCursor != 0 {
		t.Errorf("expected settingsCursor 0 after wheel up, got %d", m.settingsCursor)
	}
	m.showSettingsModal = false

	// 8. Redis Keys Modal
	m.showRedisModal = true
	m.redisKeys = []string{"alpha", "beta", "gamma", "delta"}
	m.redisCursor = 0
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.redisCursor != 1 {
		t.Errorf("expected redisCursor 1 after wheel down, got %d", m.redisCursor)
	}
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelUp, Action: tea.MouseActionPress})
	if m.redisCursor != 0 {
		t.Errorf("expected redisCursor 0 after wheel up, got %d", m.redisCursor)
	}
	m.showRedisModal = false

	// 9. Prune Modal (confirmation modal must ignore wheel and not leak to list)
	m.showPruneModal = true
	initialCursor := m.cursor
	m.lastWheelTime = time.Time{}
	m.handleMouse(tea.MouseMsg{Button: tea.MouseButtonWheelDown, Action: tea.MouseActionPress})
	if m.cursor != initialCursor {
		t.Errorf("expected cursor unchanged in prune modal, got %d", m.cursor)
	}
	m.showPruneModal = false

	// 10. Left click guard when modal open
	m.showThemeMenu = true
	m.activePanel = ListPanel
	m.handleMouse(tea.MouseMsg{
		X:      80,
		Y:      10,
		Button: tea.MouseButtonLeft,
		Action: tea.MouseActionPress,
	})
	if m.activePanel != ListPanel {
		t.Errorf("expected activePanel to remain ListPanel during modal, got %v", m.activePanel)
	}
}

func TestHelpKeysNavigateOneByOne(t *testing.T) {
	m := createTestModelWithContainers(5)
	m.showHelp = true
	m.helpViewport = viewport.New(80, 5)
	m.helpViewport.SetContent("line 0\nline 1\nline 2\nline 3\nline 4\nline 5\nline 6")
	m.helpViewport.GotoTop()

	// Press Down arrow -> should move exactly +1 line
	m.Update(tea.KeyMsg{Type: tea.KeyDown})
	if m.helpViewport.YOffset != 1 {
		t.Errorf("expected helpViewport YOffset 1 after KeyDown, got %d", m.helpViewport.YOffset)
	}

	// Press Up arrow -> should move exactly -1 line
	m.Update(tea.KeyMsg{Type: tea.KeyUp})
	if m.helpViewport.YOffset != 0 {
		t.Errorf("expected helpViewport YOffset 0 after KeyUp, got %d", m.helpViewport.YOffset)
	}
}
