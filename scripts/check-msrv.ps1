param(
    [ValidateSet('default','all')][string]$FeatureSet = 'default',
    [string]$ProjectRoot = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
Push-Location $ProjectRoot
try {
    $manifest = Get-Content Cargo.toml -Raw
    if ($manifest -notmatch '(?m)^rust-version\s*=\s*"(\d+\.\d+)(?:\.(\d+))?"') { throw 'Missing declared Rust MSRV' }
    $msrv = "$($Matches[1]).$(if ($Matches[2]) { $Matches[2] } else { '0' })"
    & python "$PSScriptRoot/ci/library_lock.py" --manifest-path Cargo.toml --toolchain $msrv
    if ($LASTEXITCODE) { throw 'MSRV library lock preparation failed' }
    $arguments = @("+$msrv",'check','--locked','--all-targets')
    if ($FeatureSet -eq 'all') { $arguments += '--all-features' }
    & cargo @arguments
    if ($LASTEXITCODE) { throw 'Declared MSRV does not compile' }
} finally { Pop-Location }
