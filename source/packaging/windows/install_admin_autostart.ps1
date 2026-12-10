# Install VietIME as an elevated Windows Task Scheduler startup task (no UAC prompt on login)
# Allows VietIME to type Vietnamese even inside Administrator windows & games (bypasses UIPI).
param(
    [string]$ExePath = (Join-Path $PSScriptRoot "vietime-windows.exe")
)

if (-not (Test-Path $ExePath)) {
    Write-Error "Executable not found: $ExePath"
    exit 1
}

$action = New-ScheduledTaskAction -Execute $ExePath
$trigger = New-ScheduledTaskTrigger -AtLogOn
$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0)

Register-ScheduledTask -TaskName "VietIME_AutoStart" -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force
Write-Host "Registered elevated startup task 'VietIME_AutoStart' for $ExePath"
