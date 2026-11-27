# Builds the First Gear Maker plugin: icons and manifest, the third-party notices, the WebAssembly
# component, the package check, dist/first-gear-maker-<version>.zip and solidcraft-workshop.json.
# See doc/03-build-test-install.md and doc/10-publishing.md.
#
#   ./build.ps1          build, check and zip
#   ./build.ps1 -Test    also run the plugin's test cases on SolidCraft (about two minutes)
param([switch]$Test)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

function Invoke-Step {
    param([string]$Name, [scriptblock]$Run)
    Write-Host "== $Name"
    & $Run
    if ($LASTEXITCODE -ne 0) { throw "$Name failed (exit code $LASTEXITCODE)" }
}

Invoke-Step 'icons' { python tools/make_icons.py }
Invoke-Step 'manifest' { python tools/make_manifest.py }
Invoke-Step 'third-party notices' { python tools/make_notices.py }
Push-Location first-gear-maker-src
try {
    Invoke-Step 'native tests' { cargo test --quiet }
    Invoke-Step 'wasm build' { cargo build --release --target wasm32-unknown-unknown }
}
finally { Pop-Location }
Invoke-Step 'component' {
    wasm-tools component new first-gear-maker-src/target/wasm32-unknown-unknown/release/first_gear_maker.wasm -o first-gear-maker/first-gear-maker.wasm
}
Invoke-Step 'plugin check' { solidcraft-cli plugin check first-gear-maker }
if ($Test) {
    Invoke-Step 'plugin test' { solidcraft-cli plugin test first-gear-maker --require-cases }
}
Invoke-Step 'package' { python tools/package.py }
Invoke-Step 'workshop listing' { python tools/make_workshop.py }
