#requires -Version 7
param(
    [Parameter(Mandatory)] [string] $Binary,
    [Parameter(Mandatory)] [string] $Licenses,
    [Parameter(Mandatory)] [string] $Installer
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$messagesCommit = 'cfdf48923178df4b4f040e038b423aa555a61ffc'
$messagesHash = 'ab22b0ebf82969d1c9a7208e0e9f60e5119c0c95b9dacc00eb8e5582c7d3c604'

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$version = & (Join-Path $PSScriptRoot 'version.ps1')
$compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe'
if (-not (Test-Path $compiler)) {
    throw '需要 Inno Setup 6:https://jrsoftware.org/isdl.php'
}

$output = [IO.Path]::GetFullPath($Installer, (Get-Location).Path)
$folder = Split-Path $output
New-Item -ItemType Directory -Force $folder | Out-Null
$messages = Join-Path ([IO.Path]::GetTempPath()) "$([guid]::NewGuid()).isl"
try {
    $address = "https://raw.githubusercontent.com/jrsoftware/issrc/$messagesCommit/Files/Languages/Unofficial/ChineseTraditional.isl"
    Invoke-WebRequest $address -OutFile $messages -MaximumRetryCount 5 -RetryIntervalSec 5
    if ((Get-FileHash $messages -Algorithm SHA256).Hash -ne $messagesHash) {
        throw '下載的安裝程式中文翻譯和預期不同'
    }
    & $compiler `
        "/DVersion=$version" `
        "/DBinary=$(Resolve-Path $Binary)" `
        "/DLicenses=$(Resolve-Path $Licenses)" `
        "/DIcon=$(Join-Path $root 'packaging/icons/purrdr.ico')" `
        "/DPicture=$(Join-Path $root 'packaging/icons/purrdr-desktop-256.png')" `
        "/DChineseMessages=$messages" `
        "/DOutputFolder=$folder" `
        "/DOutputName=$([IO.Path]::GetFileNameWithoutExtension($output))" `
        (Join-Path $root 'packaging/windows/purrdr.iss')
} finally {
    Remove-Item -Force -ErrorAction Ignore $messages
}
if (-not (Test-Path $output)) {
    throw "沒有產生 $output"
}
