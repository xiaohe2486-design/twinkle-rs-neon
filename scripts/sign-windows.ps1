param(
    [Parameter(Mandatory = $true)]
    [string]$FilePath
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $FilePath)) {
    throw "File to sign not found: $FilePath"
}

$resolved = (Resolve-Path -LiteralPath $FilePath).Path
$ext = [System.IO.Path]::GetExtension($resolved).ToLowerInvariant()
$supportedExts = @(".exe", ".dll", ".msi")
$tempCopy = $null
$target = $resolved

# Tauri v2 NSIS !uninstfinalize invokes signCommand on a temporary *.tmp file.
# Signing tools often determine file type by extension, so copy to *.exe, sign, and copy back.
if ($supportedExts -notcontains $ext) {
    $tempCopy = [System.IO.Path]::Combine(
        [System.IO.Path]::GetTempPath(),
        ([System.Guid]::NewGuid().ToString("N") + ".exe")
    )
    Copy-Item -LiteralPath $resolved -Destination $tempCopy -Force
    $target = $tempCopy
}

try {
    $azureEndpoint = $env:AZURE_SIGNING_ENDPOINT
    $azureAccount = $env:AZURE_SIGNING_ACCOUNT
    $azureProfile = $env:AZURE_SIGNING_PROFILE
    $pfxPath = $env:WINDOWS_SIGNING_PFX_PATH
    $pfxPassword = $env:WINDOWS_SIGNING_PFX_PASSWORD
    $timestampUrl = if ($env:WINDOWS_TIMESTAMP_URL) {
        $env:WINDOWS_TIMESTAMP_URL
    } else {
        "http://timestamp.digicert.com"
    }

    if ($azureEndpoint -and $azureAccount -and $azureProfile) {
        Write-Host "Signing $resolved via Azure Artifact Signing..."
        & artifact-signing-cli `
            -e $azureEndpoint `
            -a $azureAccount `
            -c $azureProfile `
            -d "Twinkle RS" `
            $target
        if ($LASTEXITCODE -ne 0) {
            throw "artifact-signing-cli failed with exit code $LASTEXITCODE"
        }
    } elseif ($pfxPath -and (Test-Path -LiteralPath $pfxPath)) {
        Write-Host "Signing $resolved via signtool.exe (PFX)..."
        $signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
        if (-not $signtool) {
            $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
                Sort-Object FullName -Descending |
                Select-Object -First 1 -ExpandProperty FullName
        }
        if (-not $signtool) {
            throw "signtool.exe not found in PATH or Windows Kits."
        }
        $argsList = @(
            "sign",
            "/f", $pfxPath,
            "/fd", "SHA256",
            "/tr", $timestampUrl,
            "/td", "SHA256",
            "/d", "Twinkle RS"
        )
        if ($pfxPassword) {
            $argsList += @("/p", $pfxPassword)
        }
        $argsList += $target
        & $signtool @argsList
        if ($LASTEXITCODE -ne 0) {
            throw "signtool.exe failed with exit code $LASTEXITCODE"
        }
    } else {
        throw "No signing credentials configured (AZURE_SIGNING_* or WINDOWS_SIGNING_PFX_PATH)."
    }

    $sig = Get-AuthenticodeSignature -FilePath $target
    if ($sig.Status -ne "Valid") {
        throw "Signature verification failed for ${target}: $($sig.Status) ($($sig.StatusMessage))"
    }
    Write-Host "Verified Authenticode signature: $($sig.SignerCertificate.Subject)"

    if ($tempCopy) {
        Copy-Item -LiteralPath $tempCopy -Destination $resolved -Force
    }
} finally {
    if ($tempCopy -and (Test-Path -LiteralPath $tempCopy)) {
        Remove-Item -LiteralPath $tempCopy -Force -ErrorAction SilentlyContinue
    }
}
