package tui

import (
	"strings"
	"testing"
)

func TestModel_DisconnectedEngineStartup(t *testing.T) {
	val := NewModel(nil, "")
	m := &val
	m.width = 100
	m.height = 30

	initCmd := m.Init()
	if initCmd == nil {
		t.Fatal("expected Init to return a non-nil cmd")
	}

	loadCmd := m.loadContainersCmd()
	msg := loadCmd()
	switch msg := msg.(type) {
	case containersLoadedMsg:
		if len(msg.containers) != 0 {
			t.Fatalf("expected 0 containers loaded, got %d", len(msg.containers))
		}
		m.Update(msg)
	case engineDetectedMsg:
		// If docker happened to be running
		m.Update(msg)
	default:
		t.Fatalf("unexpected msg type: %T", msg)
	}

	// Dismiss splash screen now that containers are loaded
	m.showSplash = false

	viewOutput := m.View()
	if m.provider == nil {
		if !strings.Contains(viewOutput, "No containers found") {
			t.Errorf("expected empty state in view, got:\n%s", viewOutput)
		}
		if !strings.Contains(viewOutput, "offline") {
			t.Errorf("expected offline badge in header, got:\n%s", viewOutput)
		}
	}

	// Test engine connect event
	provider := &logProvider{}
	m.Update(engineDetectedMsg{provider: provider, engine: "docker"})
	if m.provider == nil {
		t.Fatal("expected provider to be set after engineDetectedMsg")
	}
	if m.engine != "docker" {
		t.Fatalf("expected engine 'docker', got %q", m.engine)
	}
	if !strings.Contains(m.statusMsg, "Connected to docker") {
		t.Errorf("expected status 'Connected to docker', got %q", m.statusMsg)
	}

	viewWithEngine := m.View()
	if !strings.Contains(viewWithEngine, "docker") {
		t.Errorf("expected header to show engine badge 'docker', got:\n%s", viewWithEngine)
	}
}
