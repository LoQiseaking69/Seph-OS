<#
.SYNOPSIS
  SephOS VirtualBox verification harness for Windows hosts (mirrors tools/vbox/sephos-vbox.sh).

.EXAMPLE
  .\SephOS-VBox.ps1 inspect
  .\SephOS-VBox.ps1 run -Track b -Iso C:\sephos\sephos-trackb.iso
  .\SephOS-VBox.ps1 run -Track a -Iso C:\sephos\sephos-tracka-vm-selftest.iso -Timeout 1800
  .\SephOS-VBox.ps1 restore -Vm SephOS-TrackA-Test
  .\SephOS-VBox.ps1 boot -Track a -Iso C:\sephos\sephos-tracka.iso -Gui   # restore baseline, boot, leave running
  .\SephOS-VBox.ps1 shot -Vm SephOS-TrackA-Test                            # screenshot a running harness VM
  .\SephOS-VBox.ps1 stop -Vm SephOS-TrackA-Test
  .\SephOS-VBox.ps1 pin -Track a -Iso C:\sephos\sephos-tracka.iso      # make the VM boot this ISO from VirtualBox Manager

.NOTES
  Only VMs named SephOS-* are created, changed, snapshotted, started or powered off.
  Results go to .\build\vbox\<vm>\<timestamp>\ (serial.log, screen.png, vminfo.txt, run.txt).
#>
param(
  [Parameter(Position = 0, Mandatory = $true)][ValidateSet('inspect', 'run', 'restore', 'boot', 'shot', 'stop', 'pin')][string]$Command,
  [ValidateSet('a', 'b')][string]$Track,
  [string]$Iso,
  [string]$Vm,
  [ValidateSet('bios', 'efi')][string]$Firmware = 'bios',
  [int]$Timeout = 900,
  [switch]$Gui,
  [string]$OutRoot = (Join-Path (Get-Location) 'build\vbox')
)
$ErrorActionPreference = 'Stop'

function Find-VBoxManage {
  $cmd = Get-Command VBoxManage -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  foreach ($d in @($env:VBOX_MSI_INSTALL_PATH, $env:VBOX_INSTALL_PATH, "$env:ProgramFiles\Oracle\VirtualBox")) {
    if ($d -and (Test-Path (Join-Path $d 'VBoxManage.exe'))) { return (Join-Path $d 'VBoxManage.exe') }
  }
  throw 'VBoxManage.exe not found; install Oracle VirtualBox or add it to PATH'
}
$VBM = Find-VBoxManage

function VBox { param([Parameter(ValueFromRemainingArguments = $true)][string[]]$A)
  # VBoxManage writes progress ("0%...100%") to stderr. Windows PowerShell 5.1 turns redirected
  # native stderr into error records, which 'Stop' would make fatal, so judge by exit code only.
  $prev = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
  try { $out = & $VBM @A 2>&1 | ForEach-Object { "$_" } } finally { $ErrorActionPreference = $prev }
  if ($LASTEXITCODE -ne 0) { throw "VBoxManage $($A -join ' ') failed: $($out -join ' ')" }
  return $out
}
function Guard([string]$name) { if (-not $name.StartsWith('SephOS-')) { throw "refusing to touch VM '$name': harness VMs must be named SephOS-*" } }
function VmExists([string]$name) { (& $VBM list vms) -match "^`"$([regex]::Escape($name))`" " }
function VmRunning([string]$name) { (& $VBM list runningvms) -match "^`"$([regex]::Escape($name))`" " }
function HasSnapshot([string]$name, [string]$snap) {
  $prev = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
  try { $l = & $VBM snapshot $name list --machinereadable 2>$null } finally { $ErrorActionPreference = $prev }
  return [bool]($l -match "=`"$([regex]::Escape($snap))`"$")
}

switch ($Command) {
  'inspect' {
    "== VBoxManage --version"; VBox --version
    "== list vms"; VBox list vms
    "== list runningvms"; & $VBM list runningvms
    foreach ($line in (& $VBM list vms)) {
      if ($line -match '^"(SephOS-[^"]+)"') {
        "== showvminfo $($Matches[1])"
        VBox showvminfo $Matches[1] --machinereadable | Select-String -Pattern '^(name|ostype|memory|cpus|firmware|VMState|uart1|uartmode1)'
      }
    }
  }
  'restore' {
    if (-not $Vm) { throw '-Vm required' }
    Guard $Vm
    if (VmRunning $Vm) { VBox controlvm $Vm poweroff | Out-Null }
    VBox snapshot $Vm restore baseline
  }
  'boot' {
    if (-not $Track) { throw '-Track a|b required' }
    if (-not $Iso -or -not (Test-Path $Iso)) { throw '-Iso must name an existing ISO' }
    $isoAbs = (Resolve-Path $Iso).Path
    if (-not $Vm) { $Vm = "SephOS-Track$($Track.ToUpper())-Test" }
    Guard $Vm
    if (-not (VmExists $Vm)) { throw "$Vm does not exist yet; use 'run' once to create it" }
    if (VmRunning $Vm) { throw "$Vm is already running" }
    VBox snapshot $Vm restore baseline | Out-Null
    $out = Join-Path $OutRoot "$Vm\interactive"; New-Item -ItemType Directory -Force -Path $out | Out-Null
    VBox modifyvm $Vm --firmware $Firmware --uart1 0x3F8 4 --uartmode1 file (Join-Path $out 'serial.log') | Out-Null
    VBox storageattach $Vm --storagectl SATA --port 1 --device 0 --type dvddrive --medium $isoAbs | Out-Null
    $type = if ($Gui) { 'gui' } else { 'headless' }
    VBox startvm $Vm --type $type | Out-Null
    "booted $Vm ($type); serial log $out\serial.log"
  }
  'shot' {
    if (-not $Vm) { throw '-Vm required' }
    Guard $Vm
    $out = Join-Path $OutRoot "$Vm\interactive"; New-Item -ItemType Directory -Force -Path $out | Out-Null
    $png = Join-Path $out ("screen-" + (Get-Date).ToUniversalTime().ToString('HHmmss') + ".png")
    VBox controlvm $Vm screenshotpng $png | Out-Null
    "screenshot $png"
  }
  'pin' {
    # Attach the ISO and re-take the baseline snapshot WITH it attached, so starting the VM from
    # VirtualBox Manager (or restoring the snapshot) always boots SephOS instead of an empty drive.
    if (-not $Track) { throw '-Track a|b required' }
    if (-not $Iso -or -not (Test-Path $Iso)) { throw '-Iso must name an existing ISO' }
    $isoAbs = (Resolve-Path $Iso).Path
    if (-not $Vm) { $Vm = "SephOS-Track$($Track.ToUpper())-Test" }
    Guard $Vm
    if (VmRunning $Vm) { VBox controlvm $Vm poweroff | Out-Null; Start-Sleep -Seconds 3 }
    VBox modifyvm $Vm --firmware $Firmware --boot1 dvd --boot2 disk --boot3 none --boot4 none | Out-Null
    VBox storageattach $Vm --storagectl SATA --port 1 --device 0 --type dvddrive --medium $isoAbs | Out-Null
    if (HasSnapshot $Vm 'baseline') { VBox snapshot $Vm delete baseline | Out-Null }
    VBox snapshot $Vm take baseline --description "SephOS harness: clean VM with $([IO.Path]::GetFileName($isoAbs)) attached" | Out-Null
    "pinned $Vm to $isoAbs ($Firmware); baseline snapshot re-taken"
  }
  'stop' {
    if (-not $Vm) { throw '-Vm required' }
    Guard $Vm
    if (VmRunning $Vm) { try { VBox controlvm $Vm acpipowerbutton | Out-Null } catch {}
      for ($i = 0; $i -lt 30 -and (VmRunning $Vm); $i++) { Start-Sleep -Seconds 2 }
      if (VmRunning $Vm) { VBox controlvm $Vm poweroff | Out-Null } }
    "stopped $Vm"
  }
  'run' {
    if (-not $Track) { throw '-Track a|b required' }
    if (-not $Iso -or -not (Test-Path $Iso)) { throw '-Iso must name an existing ISO' }
    $isoAbs = (Resolve-Path $Iso).Path
    if (-not $Vm) { $Vm = "SephOS-Track$($Track.ToUpper())-Test" }
    Guard $Vm
    if ($Track -eq 'a') { $ok = 'SEPHOS-TRACKA-SELFTEST-PASS'; $bad = 'SEPHOS-TRACKA-SELFTEST-FAIL|Kernel panic'; $os = 'Ubuntu_64'; $mem = 2048; $cpus = 2 }
    else { $ok = 'SEPHOS-TRACKB-BOOT-OK'; $bad = 'SEPHOS-TRACKB-BOOT-FAILED|KERNEL PANIC'; $os = 'Other_64'; $mem = 256; $cpus = 1 }

    $ts = (Get-Date).ToUniversalTime().ToString('yyyyMMddTHHmmssZ')
    $out = Join-Path $OutRoot "$Vm\$ts"; New-Item -ItemType Directory -Force -Path $out | Out-Null
    $serial = Join-Path $out 'serial.log'
    @("vm=$Vm track=$Track firmware=$Firmware iso=$isoAbs",
      "sha256=$((Get-FileHash -Algorithm SHA256 $isoAbs).Hash.ToLower())",
      "vbox=$(VBox --version)") | Set-Content (Join-Path $out 'run.txt')

    if (VmRunning $Vm) { throw "$Vm is running; power it off first" }
    if (-not (VmExists $Vm)) {
      VBox createvm --name $Vm --ostype $os --register | Out-Null
      VBox modifyvm $Vm --memory $mem --cpus $cpus --firmware $Firmware --ioapic on --graphicscontroller vmsvga --vram 32 `
        --audio-driver none --usb off --nic1 nat --boot1 dvd --boot2 disk --boot3 none --boot4 none | Out-Null
      VBox storagectl $Vm --name SATA --add sata --controller IntelAhci --portcount 2 | Out-Null
      VBox storageattach $Vm --storagectl SATA --port 1 --device 0 --type dvddrive --medium emptydrive | Out-Null
    }
    if (-not (HasSnapshot $Vm 'baseline')) {
      VBox snapshot $Vm take baseline --description 'SephOS harness: clean VM, no ISO booted yet' | Out-Null
    } else {
      VBox snapshot $Vm restore baseline | Out-Null
    }
    VBox modifyvm $Vm --firmware $Firmware --uart1 0x3F8 4 --uartmode1 file $serial | Out-Null
    VBox storageattach $Vm --storagectl SATA --port 1 --device 0 --type dvddrive --medium $isoAbs | Out-Null
    VBox showvminfo $Vm --machinereadable | Set-Content (Join-Path $out 'vminfo.txt')

    $type = if ($Gui) { 'gui' } else { 'headless' }
    VBox startvm $Vm --type $type | Out-Null
    $result = 'TIMEOUT'; $deadline = (Get-Date).AddSeconds($Timeout)
    while ((Get-Date) -lt $deadline) {
      if (Test-Path $serial) {
        $text = Get-Content -Raw -ErrorAction SilentlyContinue $serial
        if ($text -match $ok) { $result = 'PASS'; break }
        if ($text -match $bad) { $result = 'FAIL'; break }
      }
      Start-Sleep -Seconds 2
    }
    try { VBox controlvm $Vm screenshotpng (Join-Path $out 'screen.png') | Out-Null } catch { Write-Warning $_ }
    if ($Track -eq 'a') {
      try { VBox controlvm $Vm acpipowerbutton | Out-Null } catch {}
      for ($i = 0; $i -lt 30 -and (VmRunning $Vm); $i++) { Start-Sleep -Seconds 2 }
    }
    if (VmRunning $Vm) { VBox controlvm $Vm poweroff | Out-Null }
    "result=$result" | Add-Content (Join-Path $out 'run.txt')
    "$result $Vm (track $Track, $Firmware) - logs in $out"
    if ($result -ne 'PASS') { exit 1 }
  }
}
