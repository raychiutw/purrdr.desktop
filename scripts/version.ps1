#requires -Version 7
$ErrorActionPreference = 'Stop'

$cargo = Get-Content -Raw (Join-Path $PSScriptRoot '../Cargo.toml')
if ($cargo -notmatch '(?ms)^\[workspace\.package\]\s*$.*?^version = "([^"]+)"') {
    throw 'Cargo.toml 沒有版號'
}
$Matches[1]
