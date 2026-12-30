<#
.SYNOPSIS
    Packs AppxManifest.xml, which is here, to Furl.msix. For build.ps1 and test.ps1. Takes MakeAppx from the Windows SDK.
#>
param([Parameter(Mandatory)][string]$To, [string]$Name, [string]$Class)
$ErrorActionPreference = 'Stop'
$tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (!$tool) { throw 'There is no MakeAppx.exe. It belongs to the Windows SDK.' }
$text = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw
if ($Name) { $text = $text.Replace('Name="Furl.Menu"', "Name=`"$Name`"") }
if ($Class) { $text = $text.Replace('3dabbf1f-b933-47f5-928f-87b2fead2113', $Class) }
$from = Join-Path ([IO.Path]::GetTempPath()) "furl-package-$PID"
New-Item -ItemType Directory $from | Out-Null
try {
    [IO.File]::WriteAllText("$from\AppxManifest.xml", $text)
    # /nv: the program, the library and the picture that it names are not in there
    $said = & $tool.FullName pack /o /nv /d $from /p $To
    if ($LASTEXITCODE) { throw "MakeAppx: $($said -join "`n")" }
} finally { Remove-Item $from -Recurse -Force }
