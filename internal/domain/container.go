package domain

import (
	"context"
	"io"
	"os/exec"
	"strings"
)

type Engine string

const (
	EngineDocker Engine = "docker"
	EnginePodman Engine = "podman"
)

type ContainerStatus string

const (
	StatusRunning ContainerStatus = "running"
	StatusExited  ContainerStatus = "exited"
	StatusPaused  ContainerStatus = "paused"
	StatusCreated ContainerStatus = "created"
	StatusUnknown ContainerStatus = "unknown"
)

type HealthStatus string

const (
	HealthNone      HealthStatus = ""
	HealthHealthy   HealthStatus = "healthy"
	HealthUnhealthy HealthStatus = "unhealthy"
	HealthStarting  HealthStatus = "starting"
)

type ContainerStats struct {
	CPU     string
	Mem     string
	MemPerc string
}

type MountDetail struct {
	Type        string `json:"Type"`
	Source      string `json:"Source"`
	Destination string `json:"Destination"`
	Mode        string `json:"Mode"`
}

type NetworkDetail struct {
	Name      string `json:"Name"`
	IPAddress string `json:"IPAddress"`
	Gateway   string `json:"Gateway"`
}

type HealthLogEntry struct {
	Start    string `json:"Start"`
	End      string `json:"End"`
	ExitCode int    `json:"ExitCode"`
	Output   string `json:"Output"`
}

type HealthDetail struct {
	Status        HealthStatus     `json:"Status"`
	FailingStreak int              `json:"FailingStreak"`
	Log           []HealthLogEntry `json:"Log"`
}

type ContainerInspectDetails struct {
	Image         string            `json:"Image"`
	Created       string            `json:"Created"`
	Platform      string            `json:"Platform"`
	Driver        string            `json:"Driver"`
	RestartCount  int               `json:"RestartCount"`
	ExitCode      int               `json:"ExitCode"`
	StartedAt     string            `json:"StartedAt"`
	FinishedAt    string            `json:"FinishedAt"`
	RestartPolicy string            `json:"RestartPolicy"`
	Command       []string          `json:"Command"`
	Entrypoint    []string          `json:"Entrypoint"`
	WorkingDir    string            `json:"WorkingDir"`
	User          string            `json:"User"`
	Hostname      string            `json:"Hostname"`
	LogDriver     string            `json:"LogDriver"`
	LogPath       string            `json:"LogPath"`
	Labels        map[string]string `json:"Labels"`
	Env           []string          `json:"Env"`
	Mounts        []MountDetail     `json:"Mounts"`
	Networks      []NetworkDetail   `json:"Networks"`
	Health        *HealthDetail     `json:"Health"`
}

type Container struct {
	ID             string
	Name           string
	Image          string
	Status         ContainerStatus
	Health         HealthStatus
	RunningFor     string
	Engine         Engine
	CPU            string
	Mem            string
	Ports          string
	Labels         map[string]string
	ComposeProject string
}

func (c Container) IsRunning() bool {
	return c.Status == StatusRunning
}

func (c Container) IsRedis() bool {
	lower := strings.ToLower(c.Name + " " + c.Image)
	if strings.Contains(lower, "redis") {
		return true
	}
	if strings.Contains(c.Ports, "6379") {
		return true
	}
	if c.Labels != nil {
		for k, v := range c.Labels {
			if strings.Contains(strings.ToLower(k+v), "redis") {
				return true
			}
		}
	}
	return false
}

type ContainerLifecycleProvider interface {
	Start(id string) error
	Stop(id string) error
	Restart(id string) error
	Pause(id string) error
	Unpause(id string) error
	Remove(id string, force bool) error
}

type LogProvider interface {
	ClearLogs(id string) error
	Logs(ctx context.Context, id string, tail int, follow bool, timestamps bool) (io.ReadCloser, error)
}

type InspectProvider interface {
	Inspect(id string) (string, error)
	ExecCmd(id string) *exec.Cmd
}

type SystemProvider interface {
	SystemPrune(all bool) (string, error)
}

type ComposeProvider interface {
	ComposeUp(project string) error
	ComposeDown(project string) error
}

type RedisProvider interface {
	RedisKeys(id string) ([]string, error)
	RedisDeleteKey(id string, key string) error
	RedisFlushDB(id string) error
}

type ContainerProvider interface {
	EngineName() Engine
	List() ([]Container, error)
	Stats() (map[string]ContainerStats, error)
	ContainerLifecycleProvider
	LogProvider
	InspectProvider
	SystemProvider
	ComposeProvider
	RedisProvider
}
