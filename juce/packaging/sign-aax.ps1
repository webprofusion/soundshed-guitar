<#
.SYNOPSIS
    Signs the Windows AAX plugin with PACE's wraptool, or checks that it is signed.

.DESCRIPTION
    Retail Pro Tools loads an AAX only once it carries a PACE signature. wraptool
    adds that signature using the signing credentials on a plugged-in iLok, and has
    signtool.exe add the Authenticode signature in the same pass.

    build_windows.bat runs this after the AAX build when GUITARFX_ENABLE_AAX=1 and
    one of the PACE identities below is set. build-installer.bat runs it with
    -VerifyOnly to decide whether the installer carries the AAX.

    Settings (environment variables):

      PACE identity, one of:
        GUITARFX_AAX_WRAP_GUID         Wrap config GUID from PACE Central.
        GUITARFX_AAX_CUSTOMER_NUMBER   PACE-issued customer number, with
        GUITARFX_AAX_CUSTOMER_NAME     the company name PACE issued it to.

      Authenticode identity, one of:
        GUITARFX_AAX_SIGN_ID           SHA1 thumbprint of a code-signing certificate in
                                       the Personal store (current user or machine).
        GUITARFX_AAX_KEYFILE           PKCS12 (.pfx) file, with its password in
        GUITARFX_AAX_KEY_PASSWORD      this variable when it has one.
        GUITARFX_AAX_SIGNTOOL_OPTIONS  The signtool options to use in place of
                                       wraptool's own, for a key the two above cannot
                                       name (a cloud KMS or other CSP key). wraptool
                                       runs signtool with exactly these and then the
                                       file, so they are a whole "sign" command: the
                                       digest, the timestamp server and the key, with
                                       any path that has a space in double quotes.
                                       The "sign" verb is added when they lack it.
                                       For example:
                                         /fd sha256 /tr http://timestamp.sectigo.com
                                         /td sha256 /f "C:\certs\chain.pem"
                                         /csp "Google Cloud KMS Provider" /kc <key>
                                       Without this, wraptool runs
                                         signtool sign /sha1 <thumbprint> /t <server>
                                       or the .pfx equivalent.

      Optional:
        GUITARFX_AAX_ACCOUNT           iLok account ID. Without it wraptool uses its
                                       default account. This script never passes the
                                       account password: wraptool keeps it in its
                                       keychain once it has been given one.
        GUITARFX_AAX_SIGNTOOL          signtool.exe to use. Needed by wraptool with
                                       GUITARFX_AAX_SIGNTOOL_OPTIONS; found in the
                                       Windows SDK when not set.
        GUITARFX_WRAPTOOL              wraptool.exe to use. Found through
                                       PACE_FUSION_HOME or the default install folder
                                       when not set.

.PARAMETER Bundle
    The .aaxplugin bundle folder.

.PARAMETER VerifyOnly
    Check the signature and change nothing. Exit code 0: signed. 1: not signed.
    2: the check itself failed.
#>
param(
    [Parameter(Mandatory = $true)][string]$Bundle,
    [switch]$VerifyOnly
)

$ErrorActionPreference = 'Stop'

function Get-EnvValue([string]$name)
{
    $value = [Environment]::GetEnvironmentVariable($name)
    if ($null -eq $value)
    {
        return ''
    }
    return $value.Trim()
}

# A console opened before the PACE tools were installed has no PACE_FUSION_HOME, and
# wraptool refuses to run without it. The installer sets it for the machine.
function Find-Wraptool
{
    $candidates = @()
    $override = Get-EnvValue 'GUITARFX_WRAPTOOL'
    if ($override)
    {
        if (-not (Test-Path -LiteralPath $override -PathType Leaf))
        {
            throw "GUITARFX_WRAPTOOL not found: `"$override`""
        }
        $candidates += $override
    }

    foreach ($fusionHome in @((Get-EnvValue 'PACE_FUSION_HOME'), [Environment]::GetEnvironmentVariable('PACE_FUSION_HOME', 'Machine')))
    {
        if ($fusionHome)
        {
            $candidates += (Join-Path $fusionHome 'bin\wraptool.exe')
        }
    }

    $versionsDir = Join-Path $env:ProgramFiles 'PACEAntiPiracy\Eden\Fusion\Versions'
    if (Test-Path -LiteralPath $versionsDir)
    {
        $candidates += Get-ChildItem -LiteralPath $versionsDir -Directory |
            Sort-Object { [int]($_.Name -replace '\D', '0') } -Descending |
            ForEach-Object { Join-Path $_.FullName 'bin\wraptool.exe' }
    }

    foreach ($candidate in $candidates)
    {
        if (Test-Path -LiteralPath $candidate -PathType Leaf)
        {
            $wraptool = (Resolve-Path -LiteralPath $candidate).Path
            if (-not (Get-EnvValue 'PACE_FUSION_HOME'))
            {
                $env:PACE_FUSION_HOME = (Split-Path -Parent (Split-Path -Parent $wraptool)) + '\'
            }
            return $wraptool
        }
    }
    return $null
}

function Find-Signtool
{
    $override = Get-EnvValue 'GUITARFX_AAX_SIGNTOOL'
    if ($override)
    {
        if (-not (Test-Path -LiteralPath $override -PathType Leaf))
        {
            throw "GUITARFX_AAX_SIGNTOOL not found: `"$override`""
        }
        return $override
    }

    $kitsBin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    if (Test-Path -LiteralPath $kitsBin)
    {
        $found = Get-ChildItem -LiteralPath $kitsBin -Directory |
            Where-Object { $_.Name -match '^\d+(\.\d+)+$' } |
            Sort-Object { [version]$_.Name } -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
            Select-Object -First 1
        if ($found)
        {
            return $found
        }
    }
    throw 'signtool.exe not found in the Windows SDK; set GUITARFX_AAX_SIGNTOOL to its path.'
}

# Windows PowerShell, and pwsh before 7.3, hand a native program an embedded double
# quote unescaped, so the program sees the argument split at it.
function ConvertTo-NativeArgument([string]$value)
{
    $legacy = $PSVersionTable.PSVersion -lt [version]'7.3'
    if (-not $legacy -and "$PSNativeCommandArgumentPassing" -eq 'Legacy')
    {
        $legacy = $true
    }
    if ($legacy)
    {
        return $value -replace '"', '\"'
    }
    return $value
}

# Exit code 0: signed. 1: not signed. 2: could not tell.
function Test-AaxSignature([string]$wraptool, [string]$binary, [switch]$Quiet)
{
    if ($wraptool)
    {
        if ($Quiet)
        {
            & $wraptool verify --in $binary *> $null
        }
        else
        {
            & $wraptool verify --in $binary | ForEach-Object { Write-Host "  $_" }
        }
        if ($LASTEXITCODE -eq 0)
        {
            return 0
        }
        return 1
    }

    # No wraptool on this machine. An Authenticode signature is what a PACE signing
    # leaves on the binary, but this check cannot tell it from a plain signtool one.
    Write-Host 'wraptool not found; checking the Authenticode signature only.'
    try
    {
        $signature = Get-AuthenticodeSignature -LiteralPath $binary -ErrorAction Stop
    }
    catch
    {
        Write-Host $_
        return 2
    }
    if ($signature.Status -eq 'Valid')
    {
        return 0
    }
    Write-Host "AAX signature status: $($signature.Status)"
    return 1
}

try
{
    if (-not (Test-Path -LiteralPath $Bundle -PathType Container))
    {
        throw "AAX bundle not found: `"$Bundle`""
    }
    $bundlePath = (Resolve-Path -LiteralPath $Bundle).Path.TrimEnd('\')
    $binary = Join-Path $bundlePath ('Contents\x64\' + (Split-Path -Leaf $bundlePath))
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf))
    {
        throw "AAX binary not found: `"$binary`""
    }

    $wraptool = Find-Wraptool

    if ($VerifyOnly)
    {
        exit (Test-AaxSignature $wraptool $binary)
    }

    if (-not $wraptool)
    {
        throw 'wraptool.exe not found. Install the PACE AAX code signing tools, or set GUITARFX_WRAPTOOL to its path.'
    }

    # A build that did not relink the AAX leaves the binary signed by the last one.
    # wraptool cannot sign a binary a second time: signtool replaces the Authenticode
    # signature, then wraptool reports "Failed to sign the target binary". The
    # signature can only still verify if the binary has not changed, so keep it.
    if ((Test-AaxSignature $wraptool $binary -Quiet) -eq 0)
    {
        Write-Host 'The AAX is already signed and has not changed since; leaving it as it is.'
        exit 0
    }

    $wrapGuid = Get-EnvValue 'GUITARFX_AAX_WRAP_GUID'
    $customerNumber = Get-EnvValue 'GUITARFX_AAX_CUSTOMER_NUMBER'
    $customerName = Get-EnvValue 'GUITARFX_AAX_CUSTOMER_NAME'
    $account = Get-EnvValue 'GUITARFX_AAX_ACCOUNT'
    $signId = (Get-EnvValue 'GUITARFX_AAX_SIGN_ID') -replace '\s', ''
    $keyFile = Get-EnvValue 'GUITARFX_AAX_KEYFILE'
    $keyPassword = [Environment]::GetEnvironmentVariable('GUITARFX_AAX_KEY_PASSWORD')
    $signtoolOptions = Get-EnvValue 'GUITARFX_AAX_SIGNTOOL_OPTIONS'

    $arguments = @('sign', '--verbose')
    if ($account)
    {
        $arguments += @('--account', $account)
    }

    if ($wrapGuid)
    {
        $arguments += @('--wcguid', $wrapGuid)
    }
    elseif ($customerNumber)
    {
        if (-not $customerName)
        {
            throw 'GUITARFX_AAX_CUSTOMER_NUMBER needs GUITARFX_AAX_CUSTOMER_NAME, the company name PACE issued it to.'
        }
        $arguments += @('--customernumber', $customerNumber, '--customername', $customerName)
    }
    else
    {
        throw 'No PACE identity: set GUITARFX_AAX_WRAP_GUID, or GUITARFX_AAX_CUSTOMER_NUMBER with GUITARFX_AAX_CUSTOMER_NAME.'
    }

    $identities = @($signId, $keyFile, $signtoolOptions) | Where-Object { $_ }
    if (@($identities).Count -ne 1)
    {
        throw 'Set exactly one of GUITARFX_AAX_SIGN_ID, GUITARFX_AAX_KEYFILE and GUITARFX_AAX_SIGNTOOL_OPTIONS.'
    }

    $secrets = @()
    if ($signId)
    {
        $arguments += @('--signid', $signId)
    }
    elseif ($keyFile)
    {
        if (-not (Test-Path -LiteralPath $keyFile -PathType Leaf))
        {
            throw "GUITARFX_AAX_KEYFILE not found: `"$keyFile`""
        }
        $arguments += @('--keyfile', $keyFile)
        if ($keyPassword)
        {
            $arguments += @('--keypassword', $keyPassword)
            $secrets += $keyPassword
        }
    }
    else
    {
        # wraptool puts nothing of its own before these, not even signtool's verb.
        if ($signtoolOptions -notmatch '^sign(\s|$)')
        {
            $signtoolOptions = "sign $signtoolOptions"
        }
        $arguments += @('--signtool', (Find-Signtool), '--explicitsigningoptions', $signtoolOptions)
    }

    if (-not $signtoolOptions -and (Get-EnvValue 'GUITARFX_AAX_SIGNTOOL'))
    {
        $arguments += @('--signtool', (Find-Signtool))
    }

    # No --out: wraptool signs the bundle where it is.
    $arguments += @('--in', $bundlePath)

    $shown = $arguments | ForEach-Object { if ($secrets -contains $_) { '********' } else { $_ } }
    Write-Host "Running: `"$wraptool`" $($shown -join ' ')"
    $nativeArguments = $arguments | ForEach-Object { ConvertTo-NativeArgument $_ }
    & $wraptool @nativeArguments
    if ($LASTEXITCODE -ne 0)
    {
        throw "wraptool sign failed with exit code $LASTEXITCODE."
    }

    Write-Host 'Checking the signature...'
    if ((Test-AaxSignature $wraptool $binary) -ne 0)
    {
        throw "wraptool signed the AAX, but its signature does not verify: `"$binary`""
    }
    Write-Host 'The AAX is signed.'
    exit 0
}
catch
{
    Write-Host "ERROR: $($_.Exception.Message)"
    if ($VerifyOnly)
    {
        exit 2
    }
    exit 1
}
