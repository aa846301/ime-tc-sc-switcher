#Requires -Version 7
<#
打包所有版本到 target\dist。本機和 GitHub Actions 都執行這一支，本機跑得過，推上去就是同樣的步驟。

  pwsh packaging/build.ps1               打包 Cargo.toml 裡的版本
  pwsh packaging/build.ps1 -Tag v2.0.0   同上，並確認標籤與 Cargo.toml 的版本一致
#>
param([string]$Tag, [string]$AhkDir)
$ErrorActionPreference = 'Stop'; $PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path $PSScriptRoot; $app = 'ime-tc-sc-switcher'
Set-Location $root

# GitHub 的 Windows 環境已內建 Inno Setup 6。
$iscc = "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles |
  ForEach-Object { "$_\Inno Setup 6\ISCC.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (!$iscc) { throw '找不到 Inno Setup 6，請先安裝：winget install JRSoftware.InnoSetup' }

$version = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).packages[0].version
if ($Tag -and $Tag -ne "v$version") { throw "標籤 $Tag 與 Cargo.toml 的版本 $version 不一致，請先改 Cargo.toml" }

# 用自己的資料夾：target\release 的程式可能正在執行，檔案會被鎖住。
$env:CARGO_TARGET_DIR = "$root\target\package"
cargo test --locked
cargo build --release --locked
$exe = "$env:CARGO_TARGET_DIR\release\$app.exe"

$dist = "$root\target\dist"
if (Test-Path $dist) { Remove-Item $dist -Recurse }
New-Item -ItemType Directory $dist | Out-Null

# 安裝版
& $iscc /Q "/DVersion=$version" "/DExe=$exe" "/DOut=$dist" "/DOutName=${app}_v${version}_setup" "$PSScriptRoot\installer.iss"

# 免安裝版
Compress-Archive $exe "$dist\${app}_v${version}_portable.zip"

# 原本的 AutoHotkey 版。GitHub 上由前一個步驟編譯好放在 $AhkDir；本機用已安裝的 AutoHotkey 編譯。
if (!$AhkDir) {
  $AhkDir = "$root\target\ahk"; New-Item -ItemType Directory -Force $AhkDir | Out-Null
  $ahk = "$env:ProgramFiles\AutoHotkey"
  if (!(Test-Path "$ahk\Compiler\Ahk2Exe.exe")) { throw '找不到 AutoHotkey v2 與 Ahk2Exe，請先安裝 AutoHotkey' }
  $source = Get-Item "$root\legacy\*.ahk"; $out = "$AhkDir\$($source.BaseName).exe"
  $p = Start-Process "$ahk\Compiler\Ahk2Exe.exe" "/in `"$source`" /out `"$out`" /base `"$ahk\v2\AutoHotkey64.exe`" /silent verbose" -Wait -PassThru
  if ($p.ExitCode -or !(Test-Path $out)) { throw "AHK 版編譯失敗：$($p.ExitCode)" }
}
Compress-Archive "$AhkDir\*" "$dist\${app}_v${version}_ahk.zip"

$files = Get-ChildItem $dist
$files | ForEach-Object { "$((Get-FileHash $_).Hash.ToLower())  $($_.Name)" } | Set-Content "$dist\SHA256SUMS.txt"

# Release 頁面的說明
(Get-Content -Raw "$PSScriptRoot\release-notes.md").Replace('{app}', $app).Replace('{version}', $version) |
  Set-Content "$root\target\release-notes.md"

$files | Format-Table Name, @{ n = 'MB'; e = { '{0:n1}' -f ($_.Length / 1MB) } }
