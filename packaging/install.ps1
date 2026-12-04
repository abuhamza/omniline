& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    [Net.ServicePointManager]::SecurityProtocol = `
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repoUrl = 'https://github.com/abuhamza/omniline'
    $installDir = if ($env:OMNILINE_INSTALL_DIR) {
        $env:OMNILINE_INSTALL_DIR
    } else {
        Join-Path $HOME '.local\bin'
    }

    $arch = if ($env:PROCESSOR_ARCHITEW6432) {
        $env:PROCESSOR_ARCHITEW6432
    } else {
        $env:PROCESSOR_ARCHITECTURE
    }

    switch ($arch.ToUpperInvariant()) {
        'AMD64' { $target = 'x86_64-pc-windows-msvc' }
        'ARM64' { $target = 'x86_64-pc-windows-msvc' }
        default {
            throw "omniline installer: unsupported Windows architecture '$arch'; see $repoUrl/releases/latest"
        }
    }

    if ($env:OMNILINE_VERSION) {
        $tag = "v$($env:OMNILINE_VERSION.TrimStart('v'))"
    } else {
        $resp = $null
        try {
            $req = [System.Net.WebRequest]::Create("$repoUrl/releases/latest")
            $resp = $req.GetResponse()
            $effectiveUrl = $resp.ResponseUri.AbsoluteUri
        } finally {
            if ($null -ne $resp) {
                $resp.Dispose()
            }
        }
        $prefix = "$repoUrl/releases/tag/"
        if (-not $effectiveUrl.StartsWith($prefix)) {
            throw "omniline installer: could not determine latest release from $effectiveUrl"
        }
        $tag = $effectiveUrl.Substring($prefix.Length)
    }

    if ($tag -notmatch '^v\d+\.\d+\.\d+$') {
        throw "omniline installer: expected a stable release tag such as v0.1.0, got '$tag'"
    }

    $version = $tag.TrimStart('v')
    $archive = "omniline-$tag-$target.zip"
    $releaseUrl = "$repoUrl/releases/download/$tag"

    $tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("omniline-install-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
    $stagedExe = $null

    try {
        $zipPath = Join-Path $tmpDir $archive
        $sumsPath = Join-Path $tmpDir 'SHA256SUMS.txt'
        $extractDir = Join-Path $tmpDir 'extracted'

        Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/$archive" -OutFile $zipPath
        Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/SHA256SUMS.txt" -OutFile $sumsPath

        $matchesFound = @()
        foreach ($line in Get-Content -LiteralPath $sumsPath) {
            if ($line -match '^([0-9a-fA-F]{64})\s+(.+)$') {
                $hash = $Matches[1].ToLowerInvariant()
                $file = $Matches[2].Trim()
                if ($file -eq $archive) {
                    $matchesFound += $hash
                }
            }
        }

        if ($matchesFound.Count -ne 1) {
            throw "omniline installer: expected one checksum entry for $archive in SHA256SUMS.txt"
        }

        $expectedHash = $matchesFound[0]
        $actualHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zipPath).Hash.ToLowerInvariant()
        if ($expectedHash -ne $actualHash) {
            throw "omniline installer: checksum mismatch for $archive"
        }

        Expand-Archive -LiteralPath $zipPath -DestinationPath $extractDir -Force
        $extractedExe = Join-Path $extractDir 'omniline.exe'
        if (-not (Test-Path -LiteralPath $extractedExe)) {
            throw 'omniline installer: archive did not contain omniline.exe'
        }

        $reportedVersion = (& $extractedExe --version | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $reportedVersion -ne "omniline $version") {
            throw "omniline installer: downloaded binary reported unexpected version '$reportedVersion'"
        }

        New-Item -ItemType Directory -Force -Path $installDir | Out-Null
        Get-ChildItem -LiteralPath $installDir -Filter 'omniline.exe.*.old' -File -ErrorAction SilentlyContinue |
            Remove-Item -Force -ErrorAction SilentlyContinue

        $destExe = Join-Path $installDir 'omniline.exe'
        $stagedExe = Join-Path $installDir (".omniline-" + [Guid]::NewGuid().ToString('N') + '.exe')
        Copy-Item -LiteralPath $extractedExe -Destination $stagedExe -Force

        $backupExe = $null
        if (Test-Path -LiteralPath $destExe -PathType Leaf) {
            $backupExe = Join-Path $installDir ("omniline.exe." + [Guid]::NewGuid().ToString('N') + '.old')
            Move-Item -LiteralPath $destExe -Destination $backupExe -Force
        }

        try {
            Move-Item -LiteralPath $stagedExe -Destination $destExe -Force
            $stagedExe = $null
        } catch {
            if ($null -ne $backupExe -and (Test-Path -LiteralPath $backupExe -PathType Leaf) -and -not (Test-Path -LiteralPath $destExe)) {
                Move-Item -LiteralPath $backupExe -Destination $destExe -Force -ErrorAction SilentlyContinue
            }
            throw
        }

        if ($null -ne $backupExe) {
            Remove-Item -LiteralPath $backupExe -Force -ErrorAction SilentlyContinue
        }

        $registerCompletions = Join-Path $extractDir 'completions/register-completions.ps1'
        if (Test-Path -LiteralPath $registerCompletions) {
            & $registerCompletions (Join-Path $extractDir 'completions/omniline.ps1')
        }

        $pathUpdated = $false
        if ($env:OMNILINE_NO_MODIFY_PATH -ne '1') {
            $normalizedInstallDir = $installDir.TrimEnd('\')
            $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
            $userEntries = @()
            if ($userPath) {
                $userEntries = $userPath -split ';' | Where-Object { $_ -ne '' }
            }
            $inUserPath = $false
            foreach ($entry in $userEntries) {
                if ($entry.TrimEnd('\') -ieq $normalizedInstallDir) {
                    $inUserPath = $true
                    break
                }
            }
            if (-not $inUserPath) {
                $newUserPath = if ($userPath) { "$userPath;$installDir" } else { $installDir }
                [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')
                $pathUpdated = $true
            }

            $sessionEntries = @()
            if ($env:Path) {
                $sessionEntries = $env:Path -split ';' | Where-Object { $_ -ne '' }
            }
            $inSessionPath = $false
            foreach ($entry in $sessionEntries) {
                if ($entry.TrimEnd('\') -ieq $normalizedInstallDir) {
                    $inSessionPath = $true
                    break
                }
            }
            if (-not $inSessionPath) {
                $env:Path = "$installDir;$env:Path"
            }
        }

        Write-Output "Installed $reportedVersion in $installDir"
        if ($pathUpdated) {
            Write-Output "Added $installDir to your user Path."
        }
    } finally {
        if ($null -ne $stagedExe -and (Test-Path -LiteralPath $stagedExe)) {
            Remove-Item -LiteralPath $stagedExe -Force -ErrorAction SilentlyContinue
        }
        if (Test-Path -LiteralPath $tmpDir) {
            Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
