package engine

import (
	"reflect"
	"testing"
)

func TestParseRedisKeysOutput(t *testing.T) {
	tests := []struct {
		name  string
		input string
		want  []string
	}{
		{
			name:  "empty input",
			input: "",
			want:  []string{},
		},
		{
			name:  "whitespace only",
			input: "   \n\n  \t  ",
			want:  []string{},
		},
		{
			name:  "single key",
			input: "my-key\n",
			want:  []string{"my-key"},
		},
		{
			name:  "multiple keys unsorted with empty lines",
			input: "zebra\n\napple\nbanana\n",
			want:  []string{"apple", "banana", "zebra"},
		},
		{
			name:  "carriage return line endings",
			input: "user:1\r\nuser:2\r\nuser:3\r\n",
			want:  []string{"user:1", "user:2", "user:3"},
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := parseRedisKeysOutput(tt.input)
			if !reflect.DeepEqual(got, tt.want) {
				t.Errorf("parseRedisKeysOutput() = %#v, want %#v", got, tt.want)
			}
		})
	}
}
