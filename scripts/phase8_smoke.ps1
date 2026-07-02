param(
  [string]$BaseUrl = "http://127.0.0.1:8000"
)

$ErrorActionPreference = "Stop"

function Invoke-Json($Method, $Path, $Body = $null) {
  $uri = $BaseUrl.TrimEnd("/") + $Path
  if ($null -eq $Body) {
    return Invoke-RestMethod -Uri $uri -Method $Method -TimeoutSec 10
  }
  $json = $Body | ConvertTo-Json -Depth 20
  return Invoke-RestMethod -Uri $uri -Method $Method -ContentType "application/json" -Body $json -TimeoutSec 10
}

$health = Invoke-RestMethod -Uri ($BaseUrl.TrimEnd("/") + "/health") -TimeoutSec 10
if ($health -ne "ok") { throw "health check failed: $health" }

$diagnostics = Invoke-Json Get "/diagnostics"
if ($diagnostics.status -ne "ok") { throw "diagnostics failed" }

$templates = Invoke-Json Get "/templates"
if ($templates.Count -lt 24) { throw "template count too small: $($templates.Count)" }

$spiral = Invoke-Json Get "/templates/golden-spiral?aspectMode=preserve&orientation=landscape&placement=center&vw=1920&vh=1080"
$rect = $spiral.primitives | Where-Object { $_.type -eq "rect" } | Select-Object -First 1
$aspect = ($rect.width * 1920) / ($rect.height * 1080)
if ([math]::Abs($aspect - 1.618033988749895) -gt 0.000001) {
  throw "golden spiral aspect mismatch: $aspect"
}

$custom = @{
  name = "Smoke Safe Box"
  primitives = @(
    @{ type = "rect"; x = 0.1; y = 0.1; width = 0.8; height = 0.8; style = "primary" }
  )
}
$report = Invoke-Json Post "/custom-templates/validate" $custom
if (-not $report.valid) { throw "custom template validation failed: $($report.errors -join '; ')" }

[pscustomobject]@{
  status = "ok"
  version = $diagnostics.version
  templateCount = $templates.Count
  goldenSpiralAspect = [math]::Round($aspect, 12)
} | ConvertTo-Json
