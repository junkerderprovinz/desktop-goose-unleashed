// Command installer installs Desktop Goose Unleashed on Windows.
// scripts/installer.mjs copies the program into payload/ and builds this
// around it.
package main

import (
	"embed"
	"fmt"
	"io/fs"
	"os"

	"github.com/junkerderprovinz/pommelporter"
)

var (
	//go:embed payload
	payload embed.FS
	//go:embed logo.svg
	logo []byte
)

// Set by the build.
var version = "0.0.0"

const id = "io.github.junkerderprovinz.desktop_goose_unleashed"

func main() {
	files, err := fs.Sub(payload, "payload")
	if err == nil {
		err = pommelporter.Run(pommelporter.App{
			Name:       "Desktop Goose Unleashed",
			ID:         id,
			Executable: "desktop-goose-unleashed.exe",
			Version:    version,
			Publisher:  "junkerderprovinz",
			Homepage:   "https://github.com/junkerderprovinz/desktop-goose-unleashed",
			Accent:     "#FFE600",
			Logo:       logo,
			Payload:    files,
			InstanceID: id,
			Choices: []pommelporter.Choice{{
				ID:      "autostart",
				Label:   map[string]string{"en": "Start with the computer", "de": "Mit dem Computer starten"},
				Default: true,
				Do:      []string{"--autostart", "on"},
				Undo:    []string{"--autostart", "off"},
			}},
		})
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
