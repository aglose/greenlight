# Installs the prebuilt greenlight.exe from a GitHub release on Windows (native x64 and Arm64);
# no Rust toolchain needed. The PowerShell twin of install.sh:
#
#   irm https://github.com/aglose/greenlight/releases/latest/download/install.ps1 | iex
#
# Each release carries this script as its `install.ps1` asset, with that release as its default
# version: .../releases/download/v1.2.3/install.ps1 installs exactly 1.2.3.
#
# It downloads greenlight-<arch>-pc-windows-msvc.zip with the release's checksums.txt, checks its
# SHA-256 and only then installs greenlight.exe, and adds the folder to the user's PATH.
#
# Environment:
#   GREENLIGHT_VERSION         the release, `1.2.3` or `v1.2.3` (default: the release this script
#                              came with, or the latest)
#   GREENLIGHT_INSTALL_DIR     where to put greenlight.exe
#                              (default: %LOCALAPPDATA%\Programs\greenlight\bin)
#   GREENLIGHT_NO_MODIFY_PATH  set to 1 to leave the user's PATH alone
#   GREENLIGHT_DOWNLOAD_URL    a base URL holding the zip and checksums.txt, instead of the release
#   GH_TOKEN / GITHUB_TOKEN    optional: sent to github.com only, against rate limits on shared CI
#                              runners

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Repo = 'aglose/greenlight'
# Set to the tag in each release's copy of this script (.github/workflows/release.yml, `draft`).
$DefaultVersion = 'latest'

function Say($msg) { [Console]::Error.WriteLine("greenlight install: $msg") }

& {
    # Windows PowerShell 5.1 does not offer TLS 1.2 by default.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $isArm64 = ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') -or ($env:PROCESSOR_ARCHITEW6432 -eq 'ARM64')
    try {
        if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { $isArm64 = $true }
    } catch {}
    $asset = if ($isArm64) { 'greenlight-aarch64-pc-windows-msvc.zip' } else { 'greenlight-x86_64-pc-windows-msvc.zip' }
    $version = if ($env:GREENLIGHT_VERSION) { $env:GREENLIGHT_VERSION } else { $DefaultVersion }
    if ($env:GREENLIGHT_DOWNLOAD_URL) {
        $base = $env:GREENLIGHT_DOWNLOAD_URL.TrimEnd('/')
    } elseif ($version -eq 'latest') {
        $base = "https://github.com/$Repo/releases/latest/download"
    } else {
        $base = "https://github.com/$Repo/releases/download/v$($version.TrimStart('v'))"
    }
    $dir = if ($env:GREENLIGHT_INSTALL_DIR) { $env:GREENLIGHT_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\greenlight\bin' }

    $token = if ($env:GH_TOKEN) { $env:GH_TOKEN } else { $env:GITHUB_TOKEN }
    function Download($url, $file) {
        $headers = @{}
        if ($token -and $url.StartsWith('https://github.com/')) { $headers['Authorization'] = "Bearer $token" }
        Invoke-WebRequest -UseBasicParsing -Headers $headers -Uri $url -OutFile $file
    }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("greenlight-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Say "downloading $asset ($version) from $base"
        Download "$base/$asset" (Join-Path $tmp $asset)
        Download "$base/checksums.txt" (Join-Path $tmp 'checksums.txt')

        $want = $null
        foreach ($line in Get-Content (Join-Path $tmp 'checksums.txt')) {
            $f = $line -split '\s+', 2
            if ($f.Count -eq 2 -and ($f[1] -eq $asset -or $f[1] -eq "*$asset")) { $want = $f[0].ToLower(); break }
        }
        if (-not $want) { throw "checksums.txt lists no $asset" }
        $got = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $asset)).Hash.ToLower()
        if ($got -ne $want) { throw "CHECKSUM MISMATCH for ${asset}: expected $want, got $got; nothing installed" }
        Say "checksum ok ($got)"

        $x = Join-Path $tmp 'x'
        Expand-Archive -Force -LiteralPath (Join-Path $tmp $asset) -DestinationPath $x
        $exe = Join-Path $x 'greenlight.exe'
        if (-not (Test-Path $exe)) { throw "$asset holds no greenlight.exe" }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        # Copied beside the old binary, then moved over it.
        $new = Join-Path $dir '.greenlight.new.exe'
        Copy-Item -Force $exe $new
        Move-Item -Force $new (Join-Path $dir 'greenlight.exe')
        Say "installed $(Join-Path $dir 'greenlight.exe')"
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @($userPath -split ';' | Where-Object { $_ })
    if ($parts -notcontains $dir) {
        if ($env:GREENLIGHT_NO_MODIFY_PATH -eq '1') {
            Say "$dir is not on your PATH; add it to run greenlight by name"
        } else {
            [Environment]::SetEnvironmentVariable('Path', (($parts + $dir) -join ';'), 'User')
            Say "added $dir to your PATH: open a new terminal to run greenlight"
        }
    }
    if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
}
