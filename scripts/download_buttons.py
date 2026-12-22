"""The download buttons the README shows, read by gen_download_buttons.py.

Each entry names a button the generator knows and where it leads. The rows,
their order, the colours and the words are the generator's, the same in every
repository.
"""

REPO = "desktop-goose-unleashed"
RELEASE = "https://github.com/junkerderprovinz/desktop-goose-unleashed/releases/latest/download/"

BUTTONS = {
    # Every release carries the desktop app under these names without the
    # version (.github/workflows/build.yml).
    "windows": RELEASE + "desktop-goose-unleashed-windows-amd64-installer.exe",
    "windows-arm": RELEASE + "desktop-goose-unleashed-windows-arm64-installer.exe",
    "macos": RELEASE + "desktop-goose-unleashed-macos-universal.dmg",
    "linux": RELEASE + "desktop-goose-unleashed-linux-amd64.deb",
    "linux-arm": RELEASE + "desktop-goose-unleashed-linux-arm64.deb",
    "flatpak": RELEASE + "desktop-goose-unleashed-linux-amd64.flatpak",
    "flatpak-arm": RELEASE + "desktop-goose-unleashed-linux-arm64.flatpak",
    "appimage": RELEASE + "desktop-goose-unleashed-linux-amd64.AppImage",
    "appimage-arm": RELEASE + "desktop-goose-unleashed-linux-arm64.AppImage",
    "unraid": "https://ca.unraid.net/apps?q=desktop+goose+unleashed",
    "mos": "https://mos-official.net/apps.html?search=Desktop%20Goose%20Unleashed",
    "zimaos": "https://github.com/junkerderprovinz/zimaos-apps#desktop-goose-unleashed",
    "umbrel": "https://github.com/junkerderprovinz/umbrel-apps#install",
    "truenas-yaml": "https://github.com/junkerderprovinz/truenas-apps#desktop-goose-unleashed",
    "compose": "https://raw.githubusercontent.com/junkerderprovinz/desktop-goose-unleashed/main/compose.yaml",
    "proxmox": "#proxmox-ve",
    "synology": "#synology",
    "qnap": "#qnap",
    "ugreen": "#ugreen",
    # A release's "Source code (zip)" is the whole repository at that tag, and
    # GitHub gives the newest one no fixed address, so this leads to the release
    # that lists it.
    "source": "https://github.com/junkerderprovinz/desktop-goose-unleashed/releases/latest",
}
