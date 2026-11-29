param(
    [Parameter(Mandatory)][string] $Package,
    [Parameter(Mandatory)][string] $Objdump,
    [Parameter(Mandatory)][string] $Runtime
)

$ErrorActionPreference = 'Stop'
$system = Join-Path $env:WINDIR 'SysWOW64'
if (!(Test-Path -LiteralPath $system)) { $system = Join-Path $env:WINDIR 'System32' }
$images = @(Get-ChildItem -LiteralPath $Package -File -Filter '*.dll')
$images += Get-Item -LiteralPath (Join-Path $Package 'Retrocycles.exe')
foreach ($image in $images) {
    $details = (& $Objdump -p $image.FullName) -join "`n"
    if ($LASTEXITCODE -ne 0 -or $details -notmatch 'file format pei-i386' -or
        $details -notmatch '(?m)^Magic\s+010b\b') {
        throw "Invalid Win32 PE image: $($image.Name)"
    }
    if ($image.Extension -eq '.dll') {
        $original = Join-Path $Runtime $image.Name
        if ((Get-FileHash -LiteralPath $image.FullName).Hash -ne (Get-FileHash -LiteralPath $original).Hash) {
            throw "Packaged DLL differs from pinned runtime: $($image.Name)"
        }
    }
    $dependencies = [regex]::Matches($details, '(?mi)DLL Name:\s*([^\r\n]+)') |
        ForEach-Object { $_.Groups[1].Value.Trim() } | Sort-Object -Unique
    Write-Host "$($image.Name) [PE32 i386] -> $($dependencies -join ', ')"
    foreach ($dependency in $dependencies) {
        if ($dependency -match '^(api|ext)-ms-win-') { continue }
        if (!(Test-Path -LiteralPath (Join-Path $Package $dependency) -PathType Leaf) -and
            !(Test-Path -LiteralPath (Join-Path $system $dependency) -PathType Leaf)) {
            throw "$($image.Name) imports missing Win32 dependency $dependency"
        }
    }
}
