param(
    [string]$BuildRoot = '',
    [string]$Bindgen = 'wasm-bindgen',
    [string]$Playwright = $env:SAPID_PLAYWRIGHT,
    [int]$Port = 8798
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/ci/local-build-paths.ps1"
$source = Split-Path -Parent $PSScriptRoot
Push-Location $source
$server = $null
$savedModule = $env:PLAYWRIGHT_MODULE
try {
    $manifest = Join-Path $source 'examples/markdown/Cargo.toml'
    $target = Get-NormalCargoTarget -ManifestPath $manifest
    if (-not $BuildRoot) { $BuildRoot = Join-Path $target 'verification/sapid/markdown' }
    $output = [IO.Path]::GetFullPath($BuildRoot)
    $web = Join-Path $output 'web'
    New-Item -ItemType Directory -Force $web | Out-Null
    python "$PSScriptRoot/ci/library_lock.py" --manifest-path $manifest
    if ($LASTEXITCODE) { throw 'Markdown fixture lock preparation failed' }
    cargo run --locked --manifest-path $manifest --bin markdown_ssr -- (Join-Path $web 'adoption.html')
    if ($LASTEXITCODE) { throw 'Markdown SSR fixture failed' }
    cargo build --locked --lib --manifest-path $manifest --target wasm32-unknown-unknown
    if ($LASTEXITCODE) { throw 'Markdown fixture build failed' }
    & $Bindgen "$target/wasm32-unknown-unknown/debug/sapid_markdown_example.wasm" --target web --out-dir $web
    if ($LASTEXITCODE) { throw 'Markdown fixture bindings failed' }
    Copy-Item examples/markdown/index.html "$web/index.html"
    Copy-Item styles/sapid.css "$web/sapid.css"
    if ($Playwright) { $env:PLAYWRIGHT_MODULE = $Playwright }
    $server = Start-Process python -ArgumentList @('-m', 'http.server', "$Port", '--bind', '127.0.0.1', '--directory', $web) -WindowStyle Hidden -PassThru
    $ready = $false
    for ($attempt = 0; $attempt -lt 30; $attempt++) {
        if ($server.HasExited) { throw 'Markdown fixture server exited' }
        try {
            Invoke-WebRequest "http://127.0.0.1:$Port" -UseBasicParsing | Out-Null
            $ready = $true
            break
        } catch { Start-Sleep -Milliseconds 200 }
    }
    if (-not $ready) { throw 'Markdown fixture server did not start' }
    node examples/markdown/acceptance.cjs "http://127.0.0.1:$Port" "$output/browser"
    if ($LASTEXITCODE) { throw 'Markdown browser acceptance failed' }
} finally {
    if ($null -ne $server -and -not $server.HasExited) { Stop-Process -Id $server.Id }
    $env:PLAYWRIGHT_MODULE = $savedModule
    Pop-Location
}
