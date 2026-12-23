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
New-TestDesign "sphere" "solid.sphere" @{radius=24}

# Compare against recorded B-rep topology and volume, including centered Kumiko.
$baseline = Get-Content -LiteralPath "$PSScriptRoot/reference.json" -Raw | ConvertFrom-Json -AsHashtable
foreach ($name in $baseline.Keys) {
    $ref = $baseline[$name]
    $parameters = @{faces=@(@{body="Body1"; name="F1:+z"}); shape=$name; size=6; depth=2}
    $design = "box.sc"
    if ($name -eq "octagon") {
        $parameters.shape = "polygon"
        $parameters.sides = 8
    } elseif ($name -eq "cylinder") {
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

# The two concentric bands have six openings each, including the six inner
# openings where the spokes meet at a tip. Check that DXF arcs cut through the plate.
@{
    entry="apply"; design="box.sc"
    params=@{
        faces=@(@{body="Body1"; name="F1:+z"}); shape="concentric"
        spokes=6; ring_spacing=5; hub_diameter=2; web=1; depth=5; projection="straight"
    }
    expect=@{
        reply=@{result=@{ok=$true; total_cells=12; faces_processed=1}}
        model=@{body_count=1; total=@{volume_mm3=3887.0672175178574; faces=48}}
        tolerance=0.000001
    }
} | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$tests/concentric.json" -Encoding utf8

$sphereCases = @(
    @{name="sphere_concentric"; shape="concentric"; projection="conformal"; cells=48; depth=2}
    @{name="sphere_straight"; shape="concentric"; projection="straight"; cells=8; depth=2}
    @{name="sphere_kumiko"; shape="kumiko"; projection="conformal"; cells=12; depth=2}
    @{name="sphere_ice_ray"; shape="ice_ray"; projection="conformal"; cells=12; depth=1.25}
    @{name="sphere_voronoi"; shape="voronoi"; projection="conformal"; cells=12; depth=3}
)
foreach ($case in $sphereCases) {
    @{
        entry="apply"; design="sphere.sc"
        params=@{
            faces=@(@{body="Body1"; index=0}); shape=$case.shape; depth=$case.depth
            advanced=$true; projection=$case.projection; max_cells=$case.cells
        }
        expect=@{reply=@{result=@{ok=$true; total_cells=$case.cells; faces_processed=1}}; model=@{body_count=1}}
    } | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$tests/$($case.name).json" -Encoding utf8
}

& $Cli plugin test $plugin --require-cases --out "$work/results"
if ($LASTEXITCODE -ne 0) { throw "SolidCraft regression failed. See $work" }

# The kernel should report spherical pocket floors at radius 24 mm minus the cut depth.
foreach ($case in $sphereCases) {
    $sphereFaces = '[{"command":"model.faces","params":{"body":"Body1"}}]' |
        & $Cli run - --in "$work/results/$($case.name).sc" --results
    if ($LASTEXITCODE -ne 0) { throw "Failed to inspect $($case.name). See $work" }
    $sphereFaces = ($sphereFaces | Out-String | ConvertFrom-Json -NoEnumerate)[0].faces
    $pocketFloors = @($sphereFaces | Where-Object { $_.sphere -and [Math]::Abs($_.sphere.radius - 24) -gt 0.00001 })
    $floorRadius = 24 - $case.depth
    if ($pocketFloors.Count -lt $case.cells -or
        ($pocketFloors | Where-Object { [Math]::Abs($_.sphere.radius - $floorRadius) -gt 0.00001 })) {
        throw "Expected $($case.depth) mm-deep spherical floors in every $($case.name) opening. See $work"
    }
}
