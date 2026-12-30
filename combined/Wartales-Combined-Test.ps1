$ErrorActionPreference = 'Stop'
$originalHash = '390D66628B94624EE72FA6D18AD8F47930ABD9FC2538D188EA4EE1CB24512E0E'
$checkboxHash = '2132E8DD1DC6B46FB11962875078AFB9B4DCFAD2B3D4069F6DF1DCCD841E8B8B'
$existingHash = '20552691B6C9FAA59E1E4801A78272A1DD14D7998D00EB6C6ED0FC71A2A58326'
$combinedCheckboxHash = 'A593A475BEB43C64EB32C7214A5A4EF1F062EA82526642930B72BD9AA23A4FEF'
$combinedExistingHash = 'FF1ABBEB102C7F793D00DDE3E68AD73945C5F1878D71A739A70E6D837DA2E87B'
$base = Join-Path $PSScriptRoot 'hlboot.dat'
$backup = Join-Path $PSScriptRoot 'hlboot.dat.devmenu.390d66628b94.bak'
function Hash-Bytes([byte[]]$data) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($data)).Replace('-', '') } finally { $sha.Dispose() }
}
function Change-Byte([byte[]]$data, [int]$offset, [byte]$expected, [byte]$replacement) {
    if ($data[$offset] -ne $expected) { throw ('Unexpected byte at 0x{0:X}' -f $offset) }
    $data[$offset] = $replacement
}
function Replace-Block([byte[]]$data, [int]$start, [int]$oldLength, [byte[]]$replacement) {
    if ($start -lt 0 -or $oldLength -lt 0 -or ($start + $oldLength) -gt $data.Length) { throw 'Invalid patch range.' }
    [byte[]]$result = New-Object byte[] ($data.Length - $oldLength + $replacement.Length)
    [Array]::Copy($data, 0, $result, 0, $start)
    [Array]::Copy($replacement, 0, $result, $start, $replacement.Length)
    [Array]::Copy($data, ($start + $oldLength), $result, ($start + $replacement.Length), ($data.Length - $start - $oldLength))
    return ,$result
}
# Only the hidden-inventory filter is changed; offsets refer to verified DevMenu v0.18 output.
function Apply-CutDeltas([byte[]]$data) {
    $patches = @(
        @{ Offset = 11884533; Before = 'GQ=='; After = 'KA==' }
        @{ Offset = 11884700; Before = 'MQ=='; After = 'NA==' }
        @{ Offset = 11884764; Before = 'LA=='; After = 'LQ8DAQsBGQ/AADyiCy0=' }
        @{ Offset = 11884776; Before = 'Gw=='; After = 'Hg==' }
        @{ Offset = 11884811; Before = 'JQ=='; After = 'KA==' }
        @{ Offset = 11884879; Before = 'NQ=='; After = 'OA==' }
        @{ Offset = 11884950; Before = 'LQ=='; After = 'OQ==' }
        @{ Offset = 11885036; Before = 'LA=='; After = 'LQ8MAQsBGQ/AADyiCy0PCygVb0cVJhQVC0cUJhIMCkcSJhASDxoPwABnKhQQLQ==' }
        @{ Offset = 11885048; Before = 'IQ=='; After = 'LQ==' }
        @{ Offset = 11885116; Before = 'MQ=='; After = 'PQ==' }
        @{ Offset = 11887953; Before = 'Yg=='; After = 'bg==' }
        @{ Offset = 11887965; Before = 'Yg=='; After = 'PlY=' }
        @{ Offset = 11888623; Before = 'Rg=='; After = 'SQ==' }
        @{ Offset = 11888627; Before = 'Rg=='; After = 'SQ==' }
        @{ Offset = 11888630; Before = 'OEY='; After = 'O0k=' }
        @{ Offset = 11888634; Before = 'Xw=='; After = 'Yg==' }
        @{ Offset = 11888636; Before = 'hw=='; After = 'lg==' }
        @{ Offset = 11888639; Before = 'Yw=='; After = 'Zg==' }
        @{ Offset = 11888641; Before = 'hw=='; After = 'lg==' }
        @{ Offset = 11888644; Before = 'eQ=='; After = '' }
        @{ Offset = 11888646; Before = 'hw=='; After = 'iICW' }
        @{ Offset = 11888650; Before = 'lQ=='; After = 'pA==' }
        @{ Offset = 11888652; Before = 'BQ=='; After = 'FA==' }
        @{ Offset = 11888656; Before = 'mg=='; After = 'qQ==' }
        @{ Offset = 11888658; Before = 'BQ=='; After = 'FA==' }
        @{ Offset = 11888662; Before = 'rg=='; After = 'vQ==' }
        @{ Offset = 11888664; Before = 'VA=='; After = 'Yw==' }
        @{ Offset = 11888668; Before = 'uQ=='; After = 'yA==' }
        @{ Offset = 11888670; Before = 'wA=='; After = 'zw==' }
        @{ Offset = 11888674; Before = 'zIDzgKeA/Q=='; After = '2w==' }
        @{ Offset = 11888682; Before = 'BA=='; After = 'Ag==' }
        @{ Offset = 11888686; Before = 'EA=='; After = 'DA==' }
        @{ Offset = 11888688; Before = 'Jg=='; After = 'Ew==' }
        @{ Offset = 11888692; Before = 'MA=='; After = 'Hw==' }
        @{ Offset = 11888694; Before = 'Nw=='; After = 'NQ==' }
        @{ Offset = 11888698; Before = 'Sg=='; After = 'Pw==' }
        @{ Offset = 11888700; Before = 'VA=='; After = 'Rg==' }
        @{ Offset = 11888704; Before = 'YA=='; After = 'WQ==' }
        @{ Offset = 11888706; Before = 'lQ=='; After = 'Yw==' }
        @{ Offset = 11888710; Before = 'aw=='; After = 'bw==' }
        @{ Offset = 11888712; Before = 'cg=='; After = 'pA==' }
        @{ Offset = 11888716; Before = 'fg=='; After = 'eg==' }
        @{ Offset = 11888718; Before = 'lQ=='; After = 'gQ==' }
        @{ Offset = 11888722; Before = 'iw=='; After = 'jQ==' }
        @{ Offset = 11888724; Before = 'lQ=='; After = 'pA==' }
        @{ Offset = 11888728; Before = ''; After = 'moE=' }
        @{ Offset = 11888729; Before = 'gb8='; After = '' }
        @{ Offset = 11888734; Before = 'vg=='; After = 'sw==' }
        @{ Offset = 11888736; Before = 'vw=='; After = 'zg==' }
        @{ Offset = 11888740; Before = ''; After = 'zYE=' }
        @{ Offset = 11888741; Before = 'gek='; After = '' }
        @{ Offset = 11888746; Before = '6A=='; After = '3Q==' }
        @{ Offset = 11888748; Before = '6Q=='; After = '+A==' }
        @{ Offset = 11888752; Before = '9YMF'; After = '94H4' }
        @{ Offset = 11888758; Before = 'AoKA'; After = 'BIMU' }
        @{ Offset = 11888764; Before = 'EA=='; After = 'EQ==' }
        @{ Offset = 11888766; Before = 'HA=='; After = 'jw==' }
        @{ Offset = 11888770; Before = 'KQ=='; After = 'Hw==' }
        @{ Offset = 11888772; Before = 'NQ=='; After = 'Kw==' }
        @{ Offset = 11888776; Before = 'Qg=='; After = 'OA==' }
        @{ Offset = 11888778; Before = 'Tg=='; After = 'RA==' }
        @{ Offset = 11888782; Before = 'Ww=='; After = 'UQ==' }
        @{ Offset = 11888784; Before = 'Zw=='; After = 'XQ==' }
        @{ Offset = 11888788; Before = 'dA=='; After = 'ag==' }
        @{ Offset = 11888790; Before = 'gA=='; After = 'dg==' }
        @{ Offset = 11888794; Before = 'jA=='; After = '' }
        @{ Offset = 11888796; Before = 'BQ=='; After = 'go8=' }
        @{ Offset = 11888800; Before = 'moKr'; After = 'm4MU' }
        @{ Offset = 11888806; Before = 'uA=='; After = 'qQ==' }
        @{ Offset = 11888808; Before = 'yQ=='; After = 'ug==' }
        @{ Offset = 11888812; Before = '1g=='; After = 'xw==' }
        @{ Offset = 11888814; Before = '5w=='; After = '2A==' }
        @{ Offset = 11888818; Before = '9A=='; After = '5YL2gKc=' }
        @{ Offset = 11888820; Before = 'BQ=='; After = 'A4MU' }
    )
    $stream = New-Object IO.MemoryStream
    try {
        $cursor = 0
        foreach ($patch in $patches) {
            $offset = [int]$patch.Offset
            [byte[]]$before = [Convert]::FromBase64String($patch.Before)
            [byte[]]$after = [Convert]::FromBase64String($patch.After)
            if ($offset -lt $cursor -or ($offset + $before.Length) -gt $data.Length) { throw 'Invalid hidden inventory patch range.' }
            for ($i = 0; $i -lt $before.Length; $i++) {
                if ($data[$offset + $i] -ne $before[$i]) { throw ('Unexpected hidden inventory byte at 0x{0:X}' -f ($offset + $i)) }
            }
            $stream.Write($data, $cursor, ($offset - $cursor))
            $stream.Write($after, 0, $after.Length)
            $cursor = $offset + $before.Length
        }
        $stream.Write($data, $cursor, ($data.Length - $cursor))
        return ,$stream.ToArray()
    } finally { $stream.Dispose() }
}
try {
    if (-not (Test-Path -LiteralPath $base -PathType Leaf)) { throw 'Copy these files into the Wartales installation folder containing hlboot.dat.' }
    $currentHash = (Get-FileHash -LiteralPath $base -Algorithm SHA256).Hash
    if ($currentHash -notin @($originalHash,$checkboxHash,$existingHash,$combinedCheckboxHash,$combinedExistingHash)) { throw 'Unsupported game build or another bytecode mod is installed. No files changed. If you have just updated Wartales, verify game files through Steam before retrying.' }
    Write-Host 'Wartales - Photomode #68 + DevMenu v0.18 (Combined Test 1)'
    Write-Host '1 - Install combined test (new-game checkbox)'
    Write-Host '2 - Install combined test (always enabled; single-player only)'
    Write-Host '3 - Restore original bytecode (Photomode only)'
    Write-Host '4 - Restore standalone DevMenu v0.18 (new-game checkbox)'
    Write-Host '5 - Restore standalone DevMenu v0.18 (always enabled; single-player only)'
    Write-Host 'Q - Quit'
    $mode = Read-Host 'Choose'
    if ($mode -eq 'Q') { return }
    if (Get-Process -Name 'Wartales' -ErrorAction SilentlyContinue) { throw 'Close Wartales before changing game bytecode.' }
    if ($mode -notin @('1','2','3','4','5')) { throw 'Unknown option. No files changed.' }
    if ($mode -eq '3' -and $currentHash -eq $originalHash) { Write-Host 'Original already installed.'; return }
    if ($currentHash -eq $originalHash) {
        if (-not (Test-Path -LiteralPath $backup)) { Copy-Item -LiteralPath $base -Destination $backup }
    }
    if (-not (Test-Path -LiteralPath $backup -PathType Leaf)) { throw 'Original backup missing. Restore your original game file first.' }
    [byte[]]$data = [IO.File]::ReadAllBytes($backup)
    if ((Hash-Bytes $data) -ne $originalHash) { throw 'Backup does not match the supported original. No game files changed.' }
    if ($mode -ne '3') {
        Change-Byte $data 0x469758 0x08 0x00
        Change-Byte $data 0xC2C612 0x31 0x00
        Change-Byte $data 0xC2E804 0x11 0x00
        Change-Byte $data 0xA7BD7D 0x2C 0x3A
        Change-Byte $data 0xA7BD7E 0x0E 0x80
        Change-Byte $data 0xBEB8D2 0x2C 0x3A
        Change-Byte $data 0xBEB8D3 0x05 0x80
        if ($mode -in @('2','5')) {
            Change-Byte $data 0x46976E 0x2C 0x3A
            Change-Byte $data 0x46976F 0x01 0x80
        }
        $data = Replace-Block $data 0x122A296 2063 ([Convert]::FromBase64String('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'))
        $data = Replace-Block $data 0xB54D06 62 ([Convert]::FromBase64String('wABvNMAAaA8SRJACAIIFggYNB4RCidKNyo3TA42HhhyClQMDA8AANuVHACYDAG9HAyYCAwdHAiQEwAA4phoBwAA1ggIEGQWRpQMtBToZBZDzAywFOCYFAx8tBTYmBgMLLgY0GQvAAGbDBi4LMgEOBQYNGQnAAGbLBi4JDhkFwADgFwktBQwkBMAAL+QaEcAAYG4LBC4RCQEQaAEKgKgICgoQJg8RADIPCgQmDxEDMg8KAlcMEBwFwABgcgsEDA0kB4LyJgQHEBkFgK8ELQUcGQjAAGbHBi4IGiYPCBszDw4YGQrAAOUUCDMKDhYkBMAAJi8aEcAAYG4LBC4REyYPEQAxDwoICBAKDwEKaDMQCgEAEApXDBAcBcAAYHILBAwNLQUKJg8RAAAKDyQEwABkfxoRwABgbgsELhEFJg8RADEPCgMIEAoPVwwQHAXAAGByCwQMDUMBwACGQQUr5AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQA'))
        $data = Replace-Block $data 0xB54CCA 60 ([Convert]::FromBase64String('wABvNMAAaA4QJZACAIIFggYNB4RCidKNyo3TA42HhhyClQMDRwAmAwBvRwMmAgMHRwIkBMAAOKUaAcAANYICBBkFkaUDLQUbGQWQ8wMsBRkmBQMfLQUXJgYDCy4GFQEKaAEOBSQHgvImBAcQGQWArwQtBQUZCMAAZscGLggDJg8IGzMPDgEaAcAA5VwIChkJwABmywYuCQgZBcAA4BcJLQUGGQvAAGbDBi4LBCQEwAAiK1cMCgYNHAXAAGByCwQMDUMBjVAFK9wEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQA'))
        $data = Replace-Block $data 0xA9B7E3 1823 ([Convert]::FromBase64String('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'))
        $data = Replace-Block $data 0x987258 421 ([Convert]::FromBase64String('wABk28AAU2Ifd43XjeEUAxUdCA0AwABkzBQHCRQUwABk18AAZNoDwAA2KJYjBwMDggaEQo3TjYeCtTk4DS4BHyYUAQUtFB0mFQEHARYqOBUWBAEWFzAVFhgBFggyFRYWKBcALhcUGRSRpRctFBImGBcLLhgQGRnAAGbLGC4ZDhkUwADgFxktFAwZGsAAZsMYLhoKJhsaEy4bCCYcGwQ/HRwuHQUkHpw8GhSPlh0eLRQCBhNDEwEDAFQGDRoEwAD0XwYDQAUEBgcBAwVRBQMHGQLAAFj+BRoJwABTfAABAQMAVAYJGgTAAPRfBgNABAQDCwA7DAsBAwVRBAMMGQrAAFj+BAEDAFQGCRoEwAD0XwYDQAQEAwsBOwwLAQMFUQQDDBkNwABY/gQBAwBUBgkaBMAA9F8GA0AEBAMLADsMCwEDBVEEAwwZDsAAWP4EWxAAXhAAAl4QAQleEAIKXhADDV4QBA4iD8AAU2EQGwjAAFNeAAEPRw0BAwUmEQ0ANAMRAgMLADoDJhINAU0MEgM/CwwtCxRHCgEDBSYRCgA0AxECAwsAOgMmEgoBTQwSAz8LDCwLFUcOAQMFJhEOADQDEQIDCwA6AyYSDgFNDBIDPwsMLQsLRwIBAwUmEQIANAMRAgYHOgMmBQIBTQwFA0AHDFoTAgEHQxMGE0MTAAFCGBkABAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEDAwEBAQEBAQEBAwEBAQEBAQEBAwEBAQEBAQEBAwEBAQEBAQEXAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQMBAA='))
        $data = Replace-Block $data 0x77812C 761 ([Convert]::FromBase64String('SsAANRYsgMMHgdCBzwAHjYeEQoIGDYDKgLSBp4niid4UAwMDgoIJwAA5vIKCDYKAgpeDyoKEB4J+gnyGHInhA4YWwAA3XpX3grWCSTk4B4RBlfmN0yQCgJQmAQIFRwEmAAFYJAKAlCYBAgVHAQMEAScBWAQkAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFJAibcgMEAFcJBAYKHAPAAGLUBQgJCiQNgvQmDA0SRwwmCwwAPw4LAQ8FQkcOJhEOADEPETkAEA8WDyYRDgA0EBECBhI6AyYUDgFNExQQQRITRxImCBINJBabczgIFgMmCBINJBabdDkIFhcmCBIGGRfAAECaCD8YF0cYJhUYDkcVJhoVChkZjdsaLhkOJAKAlCYHAgpHByYGBwtHBhkFwABmwwZHBSYVGA5HFSYIFQYDGwBXCRsGChwDwABi1AUICQomCBINJBabdTgIFgMmCBINJBaF8zkIFgskAoCUJgcCCkcHJh0HCEcdJhwdMyYIEgYZF8AAQJoIARAAVx4QGwPAAF/WHBceOqA9JA2C9CYfDRNHHyYLHwA/DgsBDwVCRw4mIA4AMQ8gOQARDxYPJiAOADQRIAIGIToDJiIOAU0TIhFBIRMkAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFRyEmCCEBJCObdhsDwABgUwUIIxkSha4hRxImCBINJBabeDkIFh8kAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFJiQFEyYIIQFHJCYlJAAuJQQmJSQARyUmESQBHgMAAiURJiYkBD8nJkcnAygBOxMoGwOPlCcIEyQCgJQmBwIKRwcmBgcLRwYZBcAAZsMGRwUmCCEBGgPAAGJ1BQg6oD0kAoCUJgcCCi4HGBkEkaUHLQQWJgYHCy4GFBkrwABmywYuKxIZBMAA4BcrLQQQGQXAAGbDBi4FDiYkBRMuJAwmJSQALiUCJhEkAR4DAAIlESYmJAQ/JyYuJwUkCJw8AygBOxMoGwOPlCcIExkEwADgPiskAoCUJgcCCkcHJikHCUcpJCqbeQYTGwPAANn6KSoTJAKAlCYBAgVHAScBWABDA8AAlvwB50gRAAQEBAwEBAQEDAQEBAQEBAQEBAQEDAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQEBAQUBAQMBAQEBAQMBAQEBAQEBAQEBAQEBBwEBAQEBAwEBAQEBAQEBAQEDAwEBAQEBAQEBAQEBAQEBAQEBAQMBAQEBAQEBAQEBAwEBAQEDAQEBAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQEBAQEBBQMBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQMAA=='))
        [Array]::Copy([BitConverter]::GetBytes([int]$data.Length), 0, $data, 4, 4)
        $baseDevHash = if ($mode -in @('2','5')) { $existingHash } else { $checkboxHash }
        if ((Hash-Bytes $data) -ne $baseDevHash) { throw 'Base DevMenu output verification failed. No game files changed.' }
        if ($mode -in @('1','2')) {
            $data = Apply-CutDeltas $data
            [Array]::Copy([BitConverter]::GetBytes([int]$data.Length), 0, $data, 4, 4)
        }
    }
    $expectedHash = switch ($mode) { '1' {$combinedCheckboxHash} '2' {$combinedExistingHash} '3' {$originalHash} '4' {$checkboxHash} '5' {$existingHash} }
    if ((Hash-Bytes $data) -ne $expectedHash) { throw 'Output verification failed. No game files changed.' }
    # Use real, unique absolute filenames for all three File.Replace arguments.
    # Windows PowerShell can marshal a null string argument as an empty path.
    $token = [Guid]::NewGuid().ToString('N')
    $temp = $base + '.devmenu.' + $token + '.tmp'
    $rollback = $base + '.devmenu.' + $token + '.rollback'
    try {
        [IO.File]::WriteAllBytes($temp, $data)
        if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $expectedHash) { throw 'Temporary file verification failed.' }
        if ((Get-FileHash -LiteralPath $base -Algorithm SHA256).Hash -ne $currentHash) { throw 'Game file changed during installation. Please close the game and retry.' }
        [IO.File]::Replace($temp, $base, $rollback)
        if ((Get-FileHash -LiteralPath $base -Algorithm SHA256).Hash -ne $expectedHash) {
            [IO.File]::Copy($rollback, $base, $true)
            throw 'Installed file verification failed. Previous game file restored.'
        }
        if (Test-Path -LiteralPath $rollback) {
            Remove-Item -LiteralPath $rollback -ErrorAction SilentlyContinue
        }
    } finally {
        if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -ErrorAction SilentlyContinue }
    }
    switch ($mode) {
        '1' { Write-Host 'Success: Combined experimental bytecode installed (new-game checkbox).' -ForegroundColor Green }
        '2' { Write-Host 'Success: Combined experimental bytecode installed (always enabled; single-player only).' -ForegroundColor Green }
        '3' { Write-Host 'Success: Original game bytecode restored.' -ForegroundColor Green }
        '4' { Write-Host 'Success: Standalone DevMenu v0.18 checkbox bytecode restored.' -ForegroundColor Green }
        '5' { Write-Host 'Success: Standalone DevMenu v0.18 always-enabled bytecode restored.' -ForegroundColor Green }
    }
    if ($mode -in @('1','2')) { Write-Host 'Hidden inventory: hold Ctrl+Shift+I to open; Ctrl+I opens the normal list.' }
    Write-Host 'Original backup retained. Start Wartales normally.'
} catch {
    Write-Host ('Installation failed: ' + $_.Exception.Message) -ForegroundColor Red
    Write-Host 'If the game file was changed, restore it with option 3 or use the original backup before launching Wartales.'
    exit 1
}
