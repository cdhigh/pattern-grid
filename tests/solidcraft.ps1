# Requires PowerShell 7 and a local SolidCraft CLI. All designs and the test
# installation are isolated from the desktop profile and the release package.
param(
    [string]$Cli = "solidcraft-cli",
    [string]$Package = (Join-Path $PSScriptRoot "../target/pattern-grid")
)
$ErrorActionPreference = "Stop"
$work = Join-Path $PSScriptRoot "../target/smoke/$([guid]::NewGuid().ToString('N'))"
$plugin = Join-Path $work "pattern-grid"
$tests = Join-Path $plugin "tests"
New-Item -ItemType Directory -Path "$plugin/icons", $tests | Out-Null
Copy-Item -LiteralPath "$Package/plugin.json", "$Package/pattern-grid.wasm" -Destination $plugin
Copy-Item -LiteralPath "$Package/icons/pattern-grid.svg" -Destination "$plugin/icons"

function New-TestDesign([string]$Name, [string]$Command, [hashtable]$Parameters) {
    $scriptPath = Join-Path $work "$Name.json"
    ConvertTo-Json -InputObject @(@{command=$Command; params=$Parameters}) -Depth 5 |
        Set-Content -LiteralPath $scriptPath -Encoding utf8
    & $Cli run $scriptPath --save "$tests/$Name.sc" --json-out "$work/$Name-stats.json"
    if ($LASTEXITCODE -ne 0) { throw "Failed to create $Name" }
}

New-TestDesign "box" "solid.box" @{length=40; width=30; height=4}
New-TestDesign "cyl" "solid.cylinder" @{diameter=32; height=20}

# Compare against the pre-migration component, including B-rep topology and volume.
$baseline = Get-Content -LiteralPath "$PSScriptRoot/reference.json" -Raw | ConvertFrom-Json -AsHashtable
foreach ($name in $baseline.Keys) {
    $ref = $baseline[$name]
    $parameters = @{faces=@(@{body="Body1"; name="F1:+z"}); shape=$name; size=6; depth=2}
    $design = "box.sc"
    if ($name -eq "cylinder") {
        $design = "cyl.sc"
        $parameters.faces[0].name = "F1:side"
        $parameters.shape = "circle"
        $parameters.size = 8
    } elseif ($name -eq "multi") {
        $parameters.shape = "square"
        $parameters.mode = "raised"
        $parameters.projection = "straight"
        $parameters.faces += @{body="Body1"; name="F1:-z"}
    }
    $case = @{
        entry="apply"; design=$design; params=$parameters
        expect=@{
            reply=@{result=@{ok=$true; total_cells=$ref.cells; faces_processed=$parameters.faces.Count}}
            model=@{body_count=1; total=@{volume_mm3=$ref.volume; faces=$ref.faces; edges=$ref.edges}}
            tolerance=0.000001
        }
    }
    $case | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$tests/$name.json" -Encoding utf8
}
& $Cli plugin test $plugin --require-cases --out "$work/results"
if ($LASTEXITCODE -ne 0) { throw "SolidCraft regression failed. See $work" }
