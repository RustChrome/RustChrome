param(
  [switch]$InstallWebView2
)
# RustChrome 0.3.0 setup for Windows. Verifies the published checksum.
$ErrorActionPreference = 'Stop'
$Version = '0.3.0'
$Base = "https://github.com/RustChrome/RustChrome/releases/download/v$Version"

# The WebView2 Runtime is a shared Windows component; it is not the Edge browser
# and does not require Edge to be installed. Only the rendering engine is shared.
# Official bootstrapper: downloads the Evergreen Runtime matching the CPU.
# See https://developer.microsoft.com/microsoft-edge/webview2/
$WebView2Bootstrapper = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'
if ($InstallWebView2) {
  $Installer = Join-Path $env:TEMP 'MicrosoftEdgeWebview2Setup.exe'
  Write-Host 'Downloading the Microsoft Edge WebView2 Runtime bootstrapper...'
  Invoke-WebRequest -Uri $WebView2Bootstrapper -OutFile $Installer
  $sig = Get-AuthenticodeSignature -FilePath $Installer
  if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'Microsoft') {
    throw "WebView2 installer signature check failed: $($sig.Status)"
  }
  Write-Host 'Installing the WebView2 Runtime (this does not install Microsoft Edge)...'
  $p = Start-Process -FilePath $Installer -ArgumentList '/silent', '/install' -PassThru -Wait
  if ($p.ExitCode -ne 0) { throw "WebView2 Runtime installation failed with exit code $($p.ExitCode)" }
  Remove-Item $Installer -Force -ErrorAction SilentlyContinue
}

$Arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64' } else { 'x86_64' }
$Zip = "rustchrome-$Version-$Arch-windows.zip"
$Tmp = Join-Path $env:TEMP "rustchrome-$Version-$Arch"
$Dest = Join-Path $env:LOCALAPPDATA 'RustChrome'
New-Item -ItemType Directory -Force -Path $Tmp, $Dest | Out-Null

Write-Host "Downloading RustChrome $Version ($Arch)..."
Invoke-WebRequest -Uri "$Base/$Zip" -OutFile (Join-Path $Tmp $Zip)
Invoke-WebRequest -Uri "$Base/$Zip.sha256" -OutFile (Join-Path $Tmp "$Zip.sha256")

$expected = ((Get-Content (Join-Path $Tmp "$Zip.sha256") -Raw) -split '\s+')[0].ToLowerInvariant()
$actual = (Get-FileHash (Join-Path $Tmp $Zip) -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch: expected $expected, got $actual" }

Expand-Archive -Path (Join-Path $Tmp $Zip) -DestinationPath $Dest -Force
$exe = Join-Path $Dest 'rustchrome.exe'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\RustChrome.lnk'
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut($shortcut)
$link.TargetPath = $exe
# Keep the working directory somewhere that always exists. If the app folder is
# deleted, a shortcut whose working directory points at it makes Windows open
# Explorer instead of failing cleanly (issue #18).
$link.WorkingDirectory = $env:WINDIR
$link.IconLocation = "$exe,0"
$link.Save()

Write-Host "RustChrome $Version ($Arch) installed to $Dest"
Write-Host "Start Menu shortcut: $shortcut"
Write-Host 'To remove both the shortcut and the app folder, run scripts\uninstall-windows.ps1'
