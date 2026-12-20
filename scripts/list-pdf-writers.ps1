<#
.SYNOPSIS
Lists every non-test call under src-tauri/src that writes a file.

.DESCRIPTION
Plan 177 A1, task 1. Prints one line per call, as `<file>:<line>: <text>`,
for these forms: `.save(`, `.save_to(`, `.save_modern(`,
`.save_with_options(` (the lopdf writers), `fs::copy(` and `fs::write(`.

Skipped: `*_tests.rs` files, the item after `#[cfg(test)]` (or
`#[cfg(all(test, ...))]`), and lines that start with `//`.

The match is on text, so a `.save(` of an image or a call inside a string
shows too. The class test `src-tauri/src/util/atomic_write_class_tests.rs`
holds the allow list with one reason per entry; this script only lists.

.PARAMETER Root
The source folder to scan. Default: src-tauri/src of this repo.
#>
param(
    [string]$Root = (Join-Path $PSScriptRoot '..\src-tauri\src')
)

$ErrorActionPreference = 'Stop'
$writerPattern = '\.save(_to|_modern|_with_options)?\(|fs::copy\(|fs::write\('
$testAttribute = '^#\[cfg\((all\()?test[,)]'

function Get-BraceDelta([string]$Line) {
    return ($Line.Split('{').Count - 1) - ($Line.Split('}').Count - 1)
}

# A test item ends when its braces close, or at `;` when it has no body.
function Test-TestItemEnd([string]$Line, [int]$Depth, [bool]$Opened) {
    if ($Opened) { return $Depth -le 0 }
    return $Line.TrimEnd().EndsWith(';')
}

function Get-WriterLine([string[]]$Lines) {
    $skipping = $false
    $depth = 0
    $opened = $false
    for ($index = 0; $index -lt $Lines.Count; $index++) {
        $line = $Lines[$index]
        $trimmed = $line.Trim()
        if ($skipping) {
            $depth += Get-BraceDelta $line
            if ($line.Contains('{')) { $opened = $true }
            $skipping = -not (Test-TestItemEnd $line $depth $opened)
            continue
        }
        if ($trimmed -match $testAttribute) {
            $rest = $trimmed.Substring($trimmed.IndexOf(']') + 1).Trim()
            $depth = Get-BraceDelta $rest
            $opened = $rest.Contains('{')
            $skipping = ($rest -eq '') -or -not (Test-TestItemEnd $rest $depth $opened)
            continue
        }
        if ($trimmed.StartsWith('//')) { continue }
        if ($line -match $writerPattern) {
            [pscustomobject]@{ Line = $index + 1; Text = $trimmed }
        }
    }
}

$rootPath = (Resolve-Path -LiteralPath $Root).Path
$files = Get-ChildItem -LiteralPath $rootPath -Recurse -Filter '*.rs' -File |
    Where-Object { $_.Name -notlike '*_tests.rs' } |
    Sort-Object FullName

foreach ($file in $files) {
    $relative = $file.FullName.Substring($rootPath.Length).TrimStart('\', '/').Replace('\', '/')
    $lines = [System.IO.File]::ReadAllLines($file.FullName)
    foreach ($hit in Get-WriterLine $lines) {
        '{0}:{1}: {2}' -f $relative, $hit.Line, $hit.Text
    }
}
