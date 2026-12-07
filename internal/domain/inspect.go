package domain

import (
	"encoding/json"
	"sort"
	"strings"
)

type rawDockerInspect struct {
	Created      string `json:"Created"`
	Platform     string `json:"Platform"`
	Driver       string `json:"Driver"`
	RestartCount int    `json:"RestartCount"`
	LogPath      string `json:"LogPath"`
	Config       *struct {
		Image      string            `json:"Image"`
		Hostname   string            `json:"Hostname"`
		User       string            `json:"User"`
		WorkingDir string            `json:"WorkingDir"`
		Entrypoint []string          `json:"Entrypoint"`
		Cmd        []string          `json:"Cmd"`
		Env        []string          `json:"Env"`
		Labels     map[string]string `json:"Labels"`
	} `json:"Config"`
	HostConfig *struct {
		RestartPolicy *struct {
			Name string `json:"Name"`
		} `json:"RestartPolicy"`
		LogConfig *struct {
			Type string `json:"Type"`
			Path string `json:"Path"`
		} `json:"LogConfig"`
	} `json:"HostConfig"`
	Mounts []struct {
		Type        string `json:"Type"`
		Source      string `json:"Source"`
		Destination string `json:"Destination"`
		Mode        string `json:"Mode"`
	} `json:"Mounts"`
	NetworkSettings *struct {
		Networks map[string]struct {
			IPAddress string `json:"IPAddress"`
			Gateway   string `json:"Gateway"`
		} `json:"Networks"`
	} `json:"NetworkSettings"`
	State *struct {
		ExitCode   int    `json:"ExitCode"`
		StartedAt  string `json:"StartedAt"`
		FinishedAt string `json:"FinishedAt"`
		Health     *struct {
			Status        string `json:"Status"`
			FailingStreak int    `json:"FailingStreak"`
			Log           []struct {
				Start    string `json:"Start"`
				End      string `json:"End"`
				ExitCode int    `json:"ExitCode"`
				Output   string `json:"Output"`
			} `json:"Log"`
		} `json:"Health"`
	} `json:"State"`
}

func ParseInspectDetails(rawJSON string) (*ContainerInspectDetails, error) {
	rawJSON = strings.TrimSpace(rawJSON)
	if rawJSON == "" {
		return &ContainerInspectDetails{}, nil
	}

	var list []rawDockerInspect
	if err := json.Unmarshal([]byte(rawJSON), &list); err != nil || len(list) == 0 {
		var single rawDockerInspect
		if err2 := json.Unmarshal([]byte(rawJSON), &single); err2 != nil {
			return &ContainerInspectDetails{}, nil
		}
		list = []rawDockerInspect{single}
	}

	item := list[0]
	details := &ContainerInspectDetails{
		Created:      item.Created,
		Platform:     item.Platform,
		Driver:       item.Driver,
		RestartCount: item.RestartCount,
		LogPath:      item.LogPath,
	}

	if item.Config != nil {
		details.Image = item.Config.Image
		details.Hostname = item.Config.Hostname
		details.User = item.Config.User
		details.WorkingDir = item.Config.WorkingDir
		details.Entrypoint = item.Config.Entrypoint
		details.Command = item.Config.Cmd
		details.Env = item.Config.Env
		details.Labels = item.Config.Labels
	}

	if item.HostConfig != nil {
		if item.HostConfig.RestartPolicy != nil {
			details.RestartPolicy = item.HostConfig.RestartPolicy.Name
		}
		if item.HostConfig.LogConfig != nil {
			details.LogDriver = item.HostConfig.LogConfig.Type
			if details.LogPath == "" && item.HostConfig.LogConfig.Path != "" {
				details.LogPath = item.HostConfig.LogConfig.Path
			}
		}
	}

	for _, m := range item.Mounts {
		details.Mounts = append(details.Mounts, MountDetail{
			Type:        m.Type,
			Source:      m.Source,
			Destination: m.Destination,
			Mode:        m.Mode,
		})
	}

	if item.NetworkSettings != nil && item.NetworkSettings.Networks != nil {
		for name, net := range item.NetworkSettings.Networks {
			details.Networks = append(details.Networks, NetworkDetail{
				Name:      name,
				IPAddress: net.IPAddress,
				Gateway:   net.Gateway,
			})
		}
		sort.Slice(details.Networks, func(i, j int) bool {
			return details.Networks[i].Name < details.Networks[j].Name
		})
	}

	if item.State != nil {
		details.ExitCode = item.State.ExitCode
		details.StartedAt = item.State.StartedAt
		details.FinishedAt = item.State.FinishedAt
		if item.State.Health != nil {
			h := item.State.Health
			health := &HealthDetail{
				Status:        HealthStatus(h.Status),
				FailingStreak: h.FailingStreak,
			}
			for _, entry := range h.Log {
				health.Log = append(health.Log, HealthLogEntry{
					Start:    entry.Start,
					End:      entry.End,
					ExitCode: entry.ExitCode,
					Output:   entry.Output,
				})
			}
			details.Health = health
		}
	}

	return details, nil
}
