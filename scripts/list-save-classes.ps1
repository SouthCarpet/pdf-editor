# Plan 177 A1, fix round 2: lists the members of each class that the save
# fixes cover, as `file:line: text`. A reviewer compares the list with the
# tests of the class. The lists are word matches: a match inside a string or
# a comment is a known false positive, and the reader skips it.
#
#   .\scripts\list-save-classes.ps1                  # every class
#   .\scripts\list-save-classes.ps1 -Class cleanup   # one class
#   .\scripts\list-save-classes.ps1 -Root <checkout> # another checkout
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [ValidateSet("all", "cleanup", "caches", "error-text", "work-files", "staging")]
    [string]$Class = "all"
)

$ErrorActionPreference = "Stop"

$frontEnd = @{ Folder = "src"; Include = @("*.ts", "*.tsx") }
$rust = @{ Folder = "src-tauri/src"; Include = @("*.rs") }

$workFolderCode = @{
    Folder  = "src-tauri/src/util"
    Include = @("work_dir.rs", "pinned_dir.rs")
    Pattern = 'fs::|File::|OpenOptions|CreateFileW|\.open_file\(|\.write_file\(|\.create_file\(|\.create_dir\(|\.remove\(|rename\(|rename_into\('
}

# Each class: the question it answers, where to look, and the words to match.
# A source can carry its own pattern; if it has none, the class pattern holds.
$classes = [ordered]@{
    "cleanup"    = @{
        Title   = "Finding 1: front-end save paths that run a cleanup after the replace"
        Sources = @($frontEnd)
        Pattern = 'deleteAll\(|deleteWorkFiles\(|new WorkFiles\(|withWorkFiles\(|commitToolOutput\(|saveDocument\(|saveFormDraft\('
    }
    "caches"     = @{
        Title   = "Finding 2: caches and memos of file content, with the key of each"
        Sources = @(
            @{
                Folder  = "src-tauri/src"
                Include = @("*.rs")
                Pattern = 'cache_key\(|cache_dir|file_identity\(|sha256_file\(|OcrCacheKey \{|ocr_cache::(get|put|invalidate)\(|OnceCell|OnceLock|LazyLock|HashMap<(PathBuf|String)'
            },
            @{
                Folder  = "src"
                Include = @("*.ts", "*.tsx")
                Pattern = 'usePdfDocument\(|useShownFile\(|useFileRevision\(|useLocalPngUrl\(|renderPageThumbnail\(|new WeakMap|useQuery\(|queryKey|CachedTextIndex \{|loadKey|savedRevision\b.*=|outcome\?\.files'
            }
        )
    }
    "error-text" = @{
        Title   = "Finding 3: places that turn an error into text, drop it, or send it to the UI as a key and a detail"
        Sources = @(
            # An error value as text (`e.to_string()`, `{e}`, `{e:#}`, `{e:?}`),
            # a dropped error (`map_err(|_|`, `Err(_) =>`), the calls that
            # keep the cause, and the Pipeline rows and events. The class test
            # `no_live_code_turns_a_file_error_into_text` holds the reason of
            # each text line that stays.
            @{
                Folder  = "src-tauri/src"
                Include = @("*.rs")
                Pattern = '\b(e|error|err|refused|failure|lo_err)\.to_string\(\)|\{(e|error|err|refused|failure|lo_err)(:#|:\?|:#\?)?\}|map_err\(\|_\||Err\(_\) =>|AppError::(io_cause|pdf_load|join|from)\b|NodeError::of\(|NodeError \{|reporter\.error\('
            },
            # The raw error value or the raw key as text, and the functions
            # of lib/saveError.ts that give the translated cause.
            @{
                Folder  = "src"
                Include = @("*.ts", "*.tsx")
                Pattern = 'JSON\.stringify\(\s*([\w$]+\.)*(error|err|e)\s*\)|errors:\$\{|formatCommandError\(|saveErrorText\(|saveErrorMessageKey\(|commandErrorText\(|commandErrorDetail\(|keyedErrorText\(|saveFailureText\(|e\.message\b'
            }
        )
    }
    "work-files" = @{
        Title   = "Finding 5: opens, reads and writes of a file in the app work folder"
        Sources = @($workFolderCode, $rust)
        Pattern = 'work_dir\(\)|work_root\(\)|work_folder\(|WorkFolder::|new_work_file|work_file_path|delete_work_files|open_work_file_in|open_save_source_in|clear_work_dir|RETRY_LIST|\.commit\(|\.commit_into\(|\.finish\(|\.finish_with\(|\.keep\('
    }
    "staging"    = @{
        Title   = "Finding 6: places where the app stages document content"
        Sources = @($rust, $frontEnd)
        Pattern = 'temp_dir\(|tempfile::|tempdir\(|tempdir_in\(|TempDir|NamedTempFile|tempDir\(|work_folder\(|WorkFolder::new|workFilePath\(|new WorkFiles\(|\.newFile\('
    }
}

function Test-IsTestFile([string]$path) {
    return $path -match '(__tests__|[\\/]test[\\/]|\.test\.|_tests?\.rs$|[\\/]tests?[\\/])' -or
        $path -match 'bindings\.ts$'
}

function Show-Class([string]$name) {
    $class = $classes[$name]
    "## $name. $($class.Title)"
    $count = 0
    foreach ($source in $class.Sources) {
        $pattern = if ($source.Pattern) { $source.Pattern } else { $class.Pattern }
        $folder = Join-Path $Root $source.Folder
        $files = Get-ChildItem -LiteralPath $folder -Recurse -File -Include $source.Include |
            Where-Object { -not (Test-IsTestFile $_.FullName) } |
            Sort-Object FullName
        foreach ($file in $files) {
            $relative = $file.FullName.Substring($Root.Length + 1).Replace("\", "/")
            foreach ($match in Select-String -LiteralPath $file.FullName -Pattern $pattern) {
                "{0}:{1}: {2}" -f $relative, $match.LineNumber, $match.Line.Trim()
                $count++
            }
        }
    }
    "-- $count lines"
    ""
}

$names = if ($Class -eq "all") { $classes.Keys } else { @($Class) }
foreach ($name in $names) {
    if (-not $classes.Contains($name)) { throw "class '$name' has no entry yet" }
    Show-Class $name
}
