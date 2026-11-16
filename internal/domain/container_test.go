package domain_test

import (
	"testing"

	"github.com/joaooliveiratech/monobox/internal/domain"
)

func TestContainer_IsRunning(t *testing.T) {
	c1 := domain.Container{Status: domain.StatusRunning}
	if !c1.IsRunning() {
		t.Errorf("expected IsRunning() = true for StatusRunning")
	}

	c2 := domain.Container{Status: domain.StatusExited}
	if c2.IsRunning() {
		t.Errorf("expected IsRunning() = false for StatusExited")
	}

	c3 := domain.Container{Status: domain.StatusPaused}
	if c3.IsRunning() {
		t.Errorf("expected IsRunning() = false for StatusPaused")
	}
}

func TestContainer_IsRedis(t *testing.T) {
	c1 := domain.Container{Name: "redis-db"}
	if !c1.IsRedis() {
		t.Errorf("expected IsRedis() = true for name redis-db")
	}

	c2 := domain.Container{Image: "bitnami/redis:latest"}
	if !c2.IsRedis() {
		t.Errorf("expected IsRedis() = true for image bitnami/redis")
	}

	c3 := domain.Container{Ports: "0.0.0.0:6379->6379/tcp"}
	if !c3.IsRedis() {
		t.Errorf("expected IsRedis() = true for port 6379")
	}

	c4 := domain.Container{Labels: map[string]string{"app": "redis-cluster"}}
	if !c4.IsRedis() {
		t.Errorf("expected IsRedis() = true for label with redis")
	}

	c5 := domain.Container{Name: "nginx", Image: "nginx:latest", Ports: "80->80/tcp"}
	if c5.IsRedis() {
		t.Errorf("expected IsRedis() = false for nginx")
	}
}
