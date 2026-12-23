#Requires -Version 7
<#
.SYNOPSIS
    Lists the frames of an .ico file: size, bit depth, bytes, PNG or BMP.

.DESCRIPTION
    Only reads the file. The setup icon and the app icon are the same file.
    Every frame below 256 px must be BMP, as in the default icon of Inno
    Setup; `pnpm tauri icon` writes PNG frames in every size. The test
    packaging\icon.test.mjs holds this rule.

.PARAMETER Path
    The .ico file. Default: src-tauri\icons\icon.ico.

.EXAMPLE
    pwsh packaging\check-icon.ps1
#>
[CmdletBinding()]
param(
    [string]$Path = (Join-Path $PSScriptRoot '..\src-tauri\icons\icon.ico')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Path).Path)
if ([BitConverter]::ToUInt16($bytes, 0) -ne 0 -or [BitConverter]::ToUInt16($bytes, 2) -ne 1) {
    throw "$Path is not an .ico file."
}

$count = [BitConverter]::ToUInt16($bytes, 4)
for ($index = 0; $index -lt $count; $index++) {
    $entry = 6 + 16 * $index
    $offset = [BitConverter]::ToUInt32($bytes, $entry + 12)
    # The first four bytes of a PNG file: 89 50 4E 47.
    $isPng = [BitConverter]::ToUInt32($bytes, $offset) -eq 0x474E5089
    [pscustomobject]@{
        # A width byte of 0 means 256.
        Size   = $bytes[$entry] -eq 0 ? 256 : [int]$bytes[$entry]
        Bits   = [BitConverter]::ToUInt16($bytes, $entry + 6)
        Bytes  = [BitConverter]::ToUInt32($bytes, $entry + 8)
        Format = $isPng ? 'PNG' : 'BMP'
    }
}
