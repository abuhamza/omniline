param(
    [Parameter(Mandatory = $true)]
    [string] $CompletionScript,

    [string] $ProfilePath = $PROFILE.CurrentUserAllHosts
)

$ErrorActionPreference = 'Stop'
$directory = Join-Path $env:LOCALAPPDATA 'omniline'
$installedScript = Join-Path $directory 'omniline-completion.ps1'
New-Item -ItemType Directory -Force -Path $directory | Out-Null
Copy-Item -LiteralPath $CompletionScript -Destination $installedScript -Force

$marker = '# Omniline PowerShell completion'
if (!(Test-Path -LiteralPath $ProfilePath) -or
    !(Select-String -LiteralPath $ProfilePath -SimpleMatch -Pattern $marker -Quiet)) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $ProfilePath) | Out-Null
    Add-Content -LiteralPath $ProfilePath -Value @'

# Omniline PowerShell completion
if ($env:LOCALAPPDATA -and (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'omniline/omniline-completion.ps1'))) {
    & (Join-Path $env:LOCALAPPDATA 'omniline/omniline-completion.ps1')
}
'@
}

& $installedScript
