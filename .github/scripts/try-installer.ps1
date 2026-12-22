# Goes through what a person does with the Windows installer: installs without a
# window, starts the goose and uninstalls her while she is still running. Needs
# an elevated shell.
param([Parameter(Mandatory)] [string] $Installer)
$ErrorActionPreference = 'Stop'

$name = 'Desktop Goose Unleashed'
$dir = "$env:ProgramFiles\$name"
$exe = "$dir\desktop-goose-unleashed.exe"
$menu = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\$name.lnk"
$key = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
$task = "$name Update"
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version

function Run([string] $file, [string[]] $arguments) {
    $said = New-TemporaryFile
    $p = Start-Process -FilePath $file -ArgumentList $arguments -Wait -PassThru -RedirectStandardError $said
    if ($p.ExitCode -ne 0) { throw "$file $arguments exited with $($p.ExitCode): $(Get-Content $said)" }
    Get-Content $said
}

function Expect([bool] $ok, [string] $what) {
    if (-not $ok) { throw "expected $what" }
    Write-Host "ok: $what"
}

function Autostart { (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -ErrorAction SilentlyContinue).$name }

$said = Run (Resolve-Path $Installer).Path @('/S')
Write-Host $said
Expect (Test-Path $exe) $exe
Expect (Test-Path "$dir\uninstall.exe") 'the uninstaller'
Expect (Test-Path $menu) 'the Start menu entry'
$entry = Get-ItemProperty $key
Expect ($entry.InstallLocation -eq $dir) "InstallLocation $dir, got $($entry.InstallLocation)"
Expect ($entry.DisplayVersion -eq $version) "DisplayVersion $version, got $($entry.DisplayVersion)"
$action = (Get-ScheduledTask -TaskName $task).Actions[0]
Expect ($action.Execute.Trim('"') -eq $exe -and $action.Arguments -eq '--update') "the task $task running $exe --update"
# The installer starts the program through the desktop, which the ARM runner lacks.
$desktop = -not ($said -match 'the desktop is not running')
if (-not $desktop) { Run $exe @('--autostart', 'on') }
Expect ((Autostart) -like "*$exe*") "the autostart of $exe, got $(Autostart)"

$app = Start-Process -FilePath $exe -PassThru
# Without the handle the exit code is gone once she has quit.
$null = $app.Handle
Start-Sleep -Seconds 20
Expect (-not $app.HasExited) 'the goose still running after 20 seconds'
# The uninstaller deletes this folder when asked to, and no other.
$memory = "$env:APPDATA\desktop-goose-unleashed.exe\EBWebView"
Expect (Test-Path $memory) "what she remembers in $memory"

if (-not $desktop) { Run $exe @('--autostart', 'off') }
Run "$dir\uninstall.exe" @('--uninstall', '/S')
Expect ($app.HasExited -and $app.ExitCode -eq 0) "the goose quitting when asked, got exit code $($app.ExitCode)"
Expect (-not (Autostart)) 'the autostart removed'
Expect (-not (Test-Path $dir)) "$dir removed"
Expect (-not (Test-Path $menu)) 'the Start menu entry removed'
Expect (-not (Test-Path $key)) 'the uninstall entry removed'
Expect (-not (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue)) 'the task removed'
