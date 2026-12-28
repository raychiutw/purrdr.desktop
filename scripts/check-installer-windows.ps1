#requires -Version 7
param([Parameter(Mandatory)] [string] $Installer)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$version = & (Join-Path $PSScriptRoot 'version.ps1')
$setup = (Resolve-Path $Installer).Path
$folder = Join-Path $env:LOCALAPPDATA 'Programs/Purrdr'
$program = Join-Path $folder 'purrdr-desktop.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Purrdr.lnk'
$settings = Join-Path $env:APPDATA 'purrdr-desktop'
$startup = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$log = Join-Path ([IO.Path]::GetTempPath()) 'purrdr-setup.log'
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Confirm-That([bool] $Condition, [string] $Problem) {
    if (-not $Condition) { throw "沒通過:$Problem" }
}

function Wait-For([scriptblock] $Condition, [string] $Problem) {
    foreach ($attempt in 1..60) {
        if (& $Condition) { return }
        Start-Sleep -Seconds 1
    }
    throw "沒通過:$Problem"
}

function Get-Installed {
    Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' |
        Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Purrdr' }
}

function Get-Running {
    Get-Process -Name 'purrdr-desktop' -ErrorAction Ignore
}

if ((Test-Path $folder) -or (Test-Path $settings)) {
    throw '這台電腦已經有 Purrdr 或它的設定,不在這裡檢查'
}

try {
    Write-Output '== 安裝'
    $installing = Start-Process $setup -ArgumentList ($quiet + "/LOG=`"$log`"") -Wait -PassThru
    if ($installing.ExitCode -ne 0) { Get-Content $log -ErrorAction Ignore }
    Confirm-That ($installing.ExitCode -eq 0) "安裝程式的結果是 $($installing.ExitCode)"
    Confirm-That (Test-Path $program) '程式沒有裝到使用者的資料夾'
    Confirm-That (Test-Path (Join-Path $folder 'THIRD-PARTY-LICENSES.html')) '沒有第三方授權清單'
    Confirm-That (Test-Path (Join-Path $folder 'purrdr.png')) '沒有系統通知的圖示'
    Confirm-That (Test-Path $shortcut) '開始選單裡沒有 Purrdr'

    $installed = Get-Installed
    Confirm-That ($null -ne $installed) '「已安裝的應用程式」裡沒有 Purrdr'
    Confirm-That ($installed.DisplayVersion -eq $version) "登記的版號不是 $version"

    $details = (Get-Item $program).VersionInfo
    Confirm-That ($details.ProductName -eq 'Purrdr') '執行檔沒有名稱'
    Confirm-That ($details.ProductVersion -eq $version) "執行檔的版號不是 $version"

    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractIcon($program, 0, 48)
    Confirm-That ($null -ne $icon) '執行檔沒有圖示'

    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    $dumpbin = & $vswhere -latest -products * -find 'VC\Tools\MSVC\**\Hostx64\x64\dumpbin.exe' |
        Select-Object -Last 1
    $libraries = & $dumpbin /nologo /dependents $program | Select-String '\.dll' | ForEach-Object { $_.Line.Trim() }
    Write-Output "用到的程式庫:$($libraries -join '、')"
    Confirm-That ($libraries.Count -gt 0) '讀不到執行檔用到的程式庫'
    Confirm-That (-not ($libraries -match '^(VCRUNTIME|MSVCP|CONCRT)')) '需要另外安裝 Visual C++ 執行階段'

    Write-Output '== 開啟'
    Start-Process $shortcut
    Wait-For { Get-Running } '程式沒有開啟'
    Wait-For {
        $running = Get-Running
        Confirm-That ($null -ne $running) '程式開啟後自己結束了'
        $running.MainWindowHandle -ne 0 -and $running.MainWindowTitle -eq 'Purrdr' -and $running.Responding
    } '程式開著但沒有視窗'
    Write-Output '視窗出現了'

    Write-Output '== 結束'
    Confirm-That ((Get-Running).CloseMainWindow()) '視窗關不掉'
    Wait-For { -not (Get-Running) } '關閉視窗後程式沒有結束'

    Write-Output '== 移除'
    Set-ItemProperty $startup -Name 'Purrdr' -Value "`"$program`" --at-login"
    $uninstaller = $installed.UninstallString.Trim('"')
    $removing = Start-Process $uninstaller -ArgumentList $quiet -Wait -PassThru
    Confirm-That ($removing.ExitCode -eq 0) "移除的結果是 $($removing.ExitCode)"
    Wait-For { -not (Test-Path $folder) } '程式的資料夾還在'
    Confirm-That (-not (Test-Path $shortcut)) '開始選單裡還有 Purrdr'
    Confirm-That ($null -eq (Get-Item $startup).GetValue('Purrdr')) '登入時還會啟動 Purrdr'
    Confirm-That ($null -eq (Get-Installed)) '「已安裝的應用程式」裡還有 Purrdr'
    Write-Output "通過:$(Split-Path -Leaf $setup)"
} finally {
    Get-Running | Stop-Process -Force
    Remove-ItemProperty $startup -Name 'Purrdr' -ErrorAction Ignore
    Remove-Item -Recurse -Force -ErrorAction Ignore $settings
}
