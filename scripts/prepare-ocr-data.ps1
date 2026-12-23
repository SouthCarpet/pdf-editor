#Requires -Version 7
# Gets the files of the GitHub release `ocr-data-1` (plan 177 A3, P2): the
# Tesseract languages that Settings > Components can download.
#
# The files come from one fixed commit of tesseract-ocr/tessdata_best, the
# `source_commit` of src-tauri/resources/ocr-languages.json. The script puts
# them into -OutDir, checks each one against the size and the SHA-256 in that
# list, and writes SHA256SUMS there (for people; the app trusts its own list).
# It creates no release and uploads nothing.
#
#   pwsh scripts/prepare-ocr-data.ps1 -OutDir A:\somewhere\ocr-data-1
#
# -WriteList writes the sizes and the hashes into the list instead of checking
# them. Use it only when a new data release changes `source_commit`.
param(
    [Parameter(Mandatory)][string]$OutDir,
    [switch]$WriteList
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ListPath = Join-Path (Split-Path $PSScriptRoot -Parent) "src-tauri/resources/ocr-languages.json"
$List = Get-Content -LiteralPath $ListPath -Raw | ConvertFrom-Json
$Source = "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/$($List.source_commit)"
New-Item -Path $OutDir -ItemType Directory -Force | Out-Null

$sums = foreach ($language in $List.languages) {
    $file = Join-Path $OutDir $language.file
    if (-not (Test-Path -LiteralPath $file)) {
        Write-Host "downloading $($language.file)"
        Invoke-WebRequest -Uri "$Source/$($language.file)" -OutFile "$file.part"
        Move-Item -LiteralPath "$file.part" -Destination $file
    }
    $size = (Get-Item -LiteralPath $file).Length
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($WriteList) {
        $language.size = $size
        $language.sha256 = $hash
    } elseif ($size -ne $language.size -or $hash -ne $language.sha256) {
        throw "$($language.file): $size bytes, SHA-256 $hash; the list says $($language.size) bytes, $($language.sha256)"
    }
    "$hash  $($language.file)"
}

# LF line ends: sha256sum -c refuses CR.
Set-Content -LiteralPath (Join-Path $OutDir "SHA256SUMS") -Value (($sums -join "`n") + "`n") -NoNewline -Encoding utf8NoBOM
if ($WriteList) {
    $json = ($List | ConvertTo-Json -Depth 4) -replace "`r", ""
    Set-Content -LiteralPath $ListPath -Value "$json`n" -NoNewline -Encoding utf8NoBOM
}
Write-Host "[OK] $($List.languages.Count) files in $OutDir"
