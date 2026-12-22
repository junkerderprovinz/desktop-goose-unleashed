use std::path::{Path, PathBuf};
use std::process::Command;

// Tools worth telling the agent about, so it reaches for what is installed instead of guessing.
const TOOLS: &[&str] = &[
    "pwsh", "powershell", "cmd", "bash", "zsh", "wsl", "winget", "choco", "scoop", "brew", "apt", "dnf", "pacman",
    "git", "gh", "node", "npm", "python", "python3", "pip", "cargo", "go", "java", "dotnet", "docker", "podman",
    "kubectl", "ssh", "rsync", "curl", "wget", "ffmpeg", "7z", "code", "systemctl",
];

/// Describes the machine the agent works on, in the words it reads before every task.
pub fn describe(work: &Path) -> String {
    let mut lines = vec![
        "You are a desktop helper and act on the computer the user is sitting at. The user approves every action, so you may work anywhere on this machine, not only in the work folder. Prefer the native tools of this system and say plainly what a command will change.".to_string(),
        String::new(),
        "## This computer".to_string(),
        format!("- System: {}", os_name()),
        format!("- Architecture: {}", std::env::consts::ARCH),
    ];
    if let Some(host) = env(&["COMPUTERNAME", "HOSTNAME"]) {
        lines.push(format!("- Computer name: {host}"));
    }
    if let Some(user) = env(&["USERNAME", "USER"]) {
        lines.push(format!("- User: {user}"));
    }
    if let Some(home) = env(&["USERPROFILE", "HOME"]) {
        lines.push(format!("- Home folder: {home}"));
    }
    lines.push(format!("- Work folder: {}", work.display()));
    lines.push(format!("- Shell for commands: {}", shell()));
    let drives = drives();
    if !drives.is_empty() {
        lines.push(format!("- Drives: {}", drives.join(", ")));
    }
    let found: Vec<&str> = TOOLS.iter().copied().filter(|t| on_path(t).is_some()).collect();
    lines.push(format!("- Installed tools: {}", found.join(", ")));
    lines.join("\n") + "\n"
}

fn env(names: &[&str]) -> Option<String> {
    names.iter().find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()))
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

#[cfg(windows)]
fn os_name() -> String {
    let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let value = |name: &str| {
        output("reg", &["query", key, "/v", name])
            .and_then(|o| o.lines().find(|l| l.contains(name)).map(|l| l.split_whitespace().skip(2).collect::<Vec<_>>().join(" ")))
    };
    let build: u32 = value("CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    // Windows 11 still calls itself Windows 10 in the registry.
    let name = value("ProductName").unwrap_or_else(|| "Windows".into());
    let name = if build >= 22000 { name.replace("Windows 10", "Windows 11") } else { name };
    format!("{name}, version {}, build {build}", value("DisplayVersion").unwrap_or_default())
}

#[cfg(target_os = "macos")]
fn os_name() -> String {
    format!("macOS {}", output("sw_vers", &["-productVersion"]).unwrap_or_default())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_name() -> String {
    std::fs::read_to_string(outside(Path::new("/etc/os-release")))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "Linux".into())
}

fn shell() -> String {
    if cfg!(windows) {
        let extra = if on_path("pwsh").is_some() { ", PowerShell 7 is there as pwsh" } else { "" };
        format!("Windows PowerShell 5.1{extra}")
    } else {
        env(&["SHELL"]).unwrap_or_else(|| "/bin/sh".into())
    }
}

fn drives() -> Vec<String> {
    if cfg!(windows) {
        (b'A'..=b'Z').map(|c| format!("{}:\\", c as char)).filter(|d| Path::new(d).exists()).collect()
    } else {
        Vec::new()
    }
}

/// A Flatpak sees the system it runs on under /run/host.
fn outside(path: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    if crate::host::sandboxed() && ["/usr", "/etc"].iter().any(|own| path.starts_with(own)) {
        return Path::new("/run/host").join(path.strip_prefix("/").unwrap());
    }
    path.to_path_buf()
}

fn on_path(tool: &str) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        env(&["PATHEXT"]).unwrap_or(".EXE;.CMD;.BAT".into()).split(';').map(str::to_lowercase).collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|dir| {
        let dir = outside(&dir);
        exts.iter().map(|e| dir.join(format!("{tool}{e}"))).find(|p| p.is_file())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_the_system_and_the_work_folder() {
        let text = super::describe(std::path::Path::new("goose-work"));
        assert!(text.contains("- System: ") && text.contains("- Work folder: goose-work"));
    }
}
