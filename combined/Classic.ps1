param([switch]$CheckOnly, [string]$GameDir, [switch]$NoPaths)
$ErrorActionPreference='Stop'
try {
    $core = Join-Path $PSScriptRoot 'Wartales-Setup.Core.dll'
    $photo = Join-Path $PSScriptRoot 'dinput8.dll'
    if ((Get-FileHash -LiteralPath $core -Algorithm SHA256).Hash -ne '__CORE_SHA256__') { throw 'Falsche Version der Setup-Bibliothek.' }
    Add-Type -Path $core
    if (!$GameDir) {
        $GameDir = $PSScriptRoot
        if (!(Test-Path -LiteralPath (Join-Path $GameDir 'hlboot.dat'))) {
            if ($CheckOnly) { throw 'Spielordner fehlt.' }
            $default = 'D:\Steam\steamapps\common\Wartales'
            $GameDir = (Read-Host "Wartales-Ordner [Enter = $default]").Trim().Trim('"')
            if (!$GameDir) { $GameDir = $default }
        }
    }
    $GameDir = (Resolve-Path -LiteralPath $GameDir).ProviderPath
    Write-Host "Wartales - Photomode + DevMenu | Test 9"
    Write-Host $GameDir
    Write-Host '1 - Kombiniert, Entwickleroption beim Spielstart'
    Write-Host '2 - Kombiniert, bestehender Einzelspieler-Spielstand'
    Write-Host '3 - Originale Spieldaten wiederherstellen, Photomode behalten'
    Write-Host '4 - DevMenu mit Entwickleroption beim Spielstart'
    Write-Host '5 - DevMenu dauerhaft im Einzelspieler'
    Write-Host 'P - Nur pruefen (Option 2)'
    Write-Host 'Q - Beenden'
    $mode = if ($CheckOnly) { 'P' } else { Read-Host 'Auswahl' }
    if ($mode -eq 'Q') { return }
    $preview = $mode -eq 'P'
    if ($preview) { $mode = '2' }
    if ($mode -notmatch '^[1-5]$') { throw 'Ungueltige Auswahl.' }
    $paths = ([int]$mode -le 2) -and !$NoPaths
    if ($paths -and !$CheckOnly) {
        $choice = Read-Host 'Alte Pfadquests ab Stufe 3 aktivieren? J = Test 9, N = Test 8'
        if ($choice -notin @('J','N')) { throw 'Abbruch. Bitte J oder N eingeben.' }
        $paths = $choice -eq 'J'
    }
    $confirm = $null
    if (!$preview) {
        $confirm = [Func[string,bool]]{
            param([string]$plan)
            Write-Host $plan
            return ((Read-Host 'Aenderungen anwenden? Mit JA bestaetigen') -eq 'JA')
        }
    }
    Write-Host 'Dateien werden geprueft ...'
    Write-Host ([Setup]::Run($GameDir,[int]$mode,$photo,$confirm,$paths))
} catch {
    Write-Host $_.Exception.GetBaseException().Message -ForegroundColor Red
    exit 1
}
