package ui

import (
	"regexp"
	"strconv"
	"strings"
)

var sparklineBlocks = []rune{' ', '▂', '▃', '▄', '▅', '▆', '▇', '█'}

func RenderSparkline(values []float64, maxLen int) string {
	return RenderStyledSparkline(values, maxLen)
}

func RenderStyledSparkline(values []float64, width int) string {
	if width <= 0 {
		width = 14
	}
	data := values
	if len(data) > width {
		data = data[len(data)-width:]
	}

	padded := make([]float64, width)
	offset := width - len(data)
	for i, v := range data {
		padded[offset+i] = v
	}

	var maxVal float64 = 100.0
	for _, v := range padded {
		if v > maxVal {
			maxVal = v
		}
	}

	var sb strings.Builder
	sb.Grow(width * 8)

	if offset > 0 {
		sb.WriteString(SparkTrackStyle.Render(strings.Repeat("░", offset)))
	}

	for i := offset; i < width; i++ {
		v := padded[i]

		ratio := v / maxVal
		if maxVal <= 100.0 && v <= 100.0 {
			ratio = v / 100.0
		}
		if ratio > 1.0 {
			ratio = 1.0
		}
		if ratio < 0 {
			ratio = 0
		}

		idx := int(ratio * float64(len(sparklineBlocks)-1))
		if idx < 0 {
			idx = 0
		}
		if idx >= len(sparklineBlocks) {
			idx = len(sparklineBlocks) - 1
		}

		blockStr := string(sparklineBlocks[idx])

		switch {
		case v >= 90.0:
			sb.WriteString(SparkErrStyle.Render(blockStr))
		case v >= 75.0:
			sb.WriteString(SparkWarnStyle.Render(blockStr))
		case v >= 40.0:
			sb.WriteString(SparkCyanStyle.Render(blockStr))
		case v <= 0:
			sb.WriteString(SparkTrackStyle.Render(blockStr))
		default:
			sb.WriteString(SparkSuccessStyle.Render(blockStr))
		}
	}

	return sb.String()
}

// RenderMiniBar renders a compact visual meter for percentage utilization
func RenderMiniBar(percent float64, width int) string {
	if width <= 0 {
		width = 10
	}
	if percent < 0 {
		percent = 0
	}
	ratio := percent / 100.0
	if ratio > 1.0 {
		ratio = 1.0
	}
	filled := int(float64(width) * ratio)
	if filled == 0 && percent > 0 {
		filled = 1
	}
	empty := width - filled
	if empty < 0 {
		empty = 0
	}

	var bar string
	filledStr := strings.Repeat("■", filled)
	switch {
	case percent >= 90.0:
		bar = SparkErrStyle.Render(filledStr)
	case percent >= 80.0:
		bar = SparkWarnStyle.Render(filledStr)
	case percent >= 50.0:
		bar = SparkCyanStyle.Render(filledStr)
	default:
		bar = SparkSuccessStyle.Render(filledStr)
	}

	track := SparkTrackStyle.Render(strings.Repeat("▱", empty))
	return bar + track
}

var percentRegex = regexp.MustCompile(`([0-9]+(?:\.[0-9]+)?)\s*%`)

func ParsePercent(s string) (float64, bool) {
	matches := percentRegex.FindStringSubmatch(s)
	if len(matches) < 2 {
		return 0, false
	}
	val, err := strconv.ParseFloat(matches[1], 64)
	if err != nil {
		return 0, false
	}
	return val, true
}
