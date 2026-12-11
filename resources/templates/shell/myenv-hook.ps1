# MyEnv CLI Auto-Switch Hook (PowerShell 5.1 & PowerShell 7+)
# Reads <DataDir>\.myenv-allowlist.json and switches PATH via <DataDir>\env\ without spawning subprocesses.
$script:MyEnvDataDir = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{MYENV_DATA_DIR_B64}}'))
$script:MyEnvAllowlistPath = Join-Path $script:MyEnvDataDir '.myenv-allowlist.json'
$script:MyEnvEnvDir = Join-Path $script:MyEnvDataDir 'env'
$script:MyEnvServicesDir = Join-Path $script:MyEnvDataDir 'services'

# Case-insensitive denylist blocking security-sensitive runtime/shell override variables in .myenv vars
$script:MyEnvDeniedVars = @(
    'PATH',
    'PATHEXT',
    'COMSPEC',
    'PSMODULEPATH',
    'SYSTEMROOT',
    'WINDIR',
    'NODE_OPTIONS',
    'NODE_EXTRA_CA_CERTS',
    'GIT_SSH_COMMAND',
    'GIT_EDITOR',
    'GIT_EXTERNAL_DIFF',
    'GIT_CONFIG_PARAMETERS',
    'GIT_EXEC_PATH',
    'PHPRC',
    'PHP_INI_SCAN_DIR',
    'PYTHONSTARTUP',
    'PYTHONPATH',
    'RUSTC_WRAPPER',
    'CARGO_BUILD_RUSTC_WRAPPER',
    'LD_PRELOAD',
    'LD_LIBRARY_PATH',
    'DYLD_INSERT_LIBRARIES',
    'HTTP_PROXY',
    'HTTPS_PROXY',
    'ALL_PROXY',
    'NO_PROXY',
    'SSL_CERT_FILE',
    'CURL_CA_BUNDLE'
)

if (-not $global:_MYENV_ORIG_PATH) {
    $global:_MYENV_ORIG_PATH = $env:PATH
}
if (-not $global:_MYENV_APPLIED_VARS) {
    $global:_MYENV_APPLIED_VARS = @{}
}
$global:_MYENV_ACTIVE_DIR = $null

function script:Test-MyEnvSafeDir {
    param(
        [string]$CandidatePath,
        [string]$AllowedRootPrefix
    )
    if ([string]::IsNullOrWhiteSpace($CandidatePath) -or [string]::IsNullOrWhiteSpace($AllowedRootPrefix)) {
        return $null
    }
    try {
        $fullPath = [IO.Path]::GetFullPath($CandidatePath)
        if ($fullPath.IndexOf(';') -ge 0 -or $fullPath.IndexOfAny([char[]]@([char]0, [char]10, [char]13)) -ge 0) {
            return $null
        }
        if (-not $fullPath.StartsWith($AllowedRootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $null
        }
        if (-not (Test-Path -LiteralPath $fullPath -PathType Container)) {
            return $null
        }
        $item = Get-Item -LiteralPath $fullPath -Force -ErrorAction Stop
        if (-not $item.PSIsContainer) {
            return $null
        }
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            return $null
        }
        # Walk parent directories up to AllowedRootPrefix to reject intermediate reparse points
        $rootTrimmed = $AllowedRootPrefix.TrimEnd('\', '/')
        $cursor = $item.Parent
        while ($null -ne $cursor -and $cursor.FullName.StartsWith($rootTrimmed, [System.StringComparison]::OrdinalIgnoreCase)) {
            if (($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                return $null
            }
            if ($cursor.FullName.Equals($rootTrimmed, [System.StringComparison]::OrdinalIgnoreCase)) {
                break
            }
            $cursor = $cursor.Parent
        }
        return $fullPath
    } catch {
        return $null
    }
}

function global:Invoke-MyEnvAutoSwitch {
    try {
        $currentDir = (Get-Location).Path
        if ($global:_MYENV_ACTIVE_DIR -eq $currentDir) {
            return
        }

        $matchedDir = $null
        if (Test-Path -LiteralPath $script:MyEnvAllowlistPath -PathType Leaf) {
            $allowlistDoc = Get-Content -LiteralPath $script:MyEnvAllowlistPath -Raw | ConvertFrom-Json
            $entries = @()
            if ($allowlistDoc -and $allowlistDoc.entries) {
                $entries = @($allowlistDoc.entries)
            }
            foreach ($entry in $entries) {
                $allowedPath = if ($entry.path) { [string]$entry.path } else { '' }
                if ([string]::IsNullOrWhiteSpace($allowedPath)) { continue }
                $normAllowed = $allowedPath.TrimEnd('\', '/')
                $normCurrent = $currentDir.TrimEnd('\', '/')
                if ($normCurrent.Equals($normAllowed, [System.StringComparison]::OrdinalIgnoreCase) -or
                    $normCurrent.StartsWith($normAllowed + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
                    $candidateFile = Join-Path $normAllowed '.myenv'
                    if (Test-Path -LiteralPath $candidateFile -PathType Leaf) {
                        $matchedDir = $normAllowed
                        break
                    }
                }
            }
        }

        # Restore original PATH and tracked environment variables before applying new project context
        if ($global:_MYENV_ORIG_PATH) {
            $env:PATH = $global:_MYENV_ORIG_PATH
        }
        foreach ($varKey in @($global:_MYENV_APPLIED_VARS.Keys)) {
            $prevVal = $global:_MYENV_APPLIED_VARS[$varKey]
            if ($null -eq $prevVal) {
                Remove-Item -LiteralPath ("Env:" + $varKey) -ErrorAction SilentlyContinue
            } else {
                Set-Item -LiteralPath ("Env:" + $varKey) -Value $prevVal
            }
        }
        $global:_MYENV_APPLIED_VARS = @{}
        $global:_MYENV_ACTIVE_DIR = $currentDir

        if (-not $matchedDir) {
            return
        }

        $myenvCfg = Get-Content -LiteralPath (Join-Path $matchedDir '.myenv') -Raw | ConvertFrom-Json
        if (-not $myenvCfg -or -not ($myenvCfg.allow -is [bool] -and $myenvCfg.allow)) {
            return
        }

        $envRootPrefix = ([IO.Path]::GetFullPath($script:MyEnvEnvDir)).TrimEnd('\', '/') + '\'
        $servicesRootPrefix = ([IO.Path]::GetFullPath($script:MyEnvServicesDir)).TrimEnd('\', '/') + '\'

        $prependPaths = New-Object System.Collections.Generic.List[string]
        if ($myenvCfg.env) {
            foreach ($prop in $myenvCfg.env.PSObject.Properties) {
                $tool = [string]$prop.Name
                $ver = [string]$prop.Value
                if (-not ($tool -match '^[A-Za-z0-9_-]{1,64}$')) { continue }
                if (-not ($ver -match '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$') -or ($ver -match '\.\.')) { continue }

                $junctionDir = Join-Path $script:MyEnvEnvDir ($tool + '-' + $ver)
                $serviceDir = Join-Path (Join-Path $script:MyEnvServicesDir $tool) $ver
                $serviceBin = Join-Path $serviceDir 'bin'

                $safeEnv = Test-MyEnvSafeDir -CandidatePath $junctionDir -AllowedRootPrefix $envRootPrefix
                if ($null -ne $safeEnv) {
                    $prependPaths.Add($safeEnv)
                    continue
                }
                $safeBin = Test-MyEnvSafeDir -CandidatePath $serviceBin -AllowedRootPrefix $servicesRootPrefix
                if ($null -ne $safeBin) {
                    $prependPaths.Add($safeBin)
                    continue
                }
                $safeDir = Test-MyEnvSafeDir -CandidatePath $serviceDir -AllowedRootPrefix $servicesRootPrefix
                if ($null -ne $safeDir) {
                    $prependPaths.Add($safeDir)
                }
            }
        }

        if ($prependPaths.Count -gt 0) {
            $env:PATH = (($prependPaths.ToArray()) -join ';') + ';' + $global:_MYENV_ORIG_PATH
        }

        if ($myenvCfg.vars) {
            foreach ($prop in $myenvCfg.vars.PSObject.Properties) {
                $k = [string]$prop.Name
                $v = [string]$prop.Value
                if (-not ($k -match '^[A-Za-z_][A-Za-z0-9_]{0,127}$')) { continue }
                if ($script:MyEnvDeniedVars -contains $k) { continue }
                if ($v.IndexOfAny([char[]]@([char]0, [char]10, [char]13)) -ge 0) { continue }
                $existingItem = Get-Item -LiteralPath ("Env:" + $k) -ErrorAction SilentlyContinue
                $global:_MYENV_APPLIED_VARS[$k] = if ($existingItem) { $existingItem.Value } else { $null }
                Set-Item -LiteralPath ("Env:" + $k) -Value $v
            }
        }
    } catch {
        # Never break interactive prompt on malformed .myenv file
    }
}

if (-not $global:_MYENV_PROMPT_WRAPPED) {
    $global:_MYENV_ORIG_PROMPT = $function:Prompt
    $global:_MYENV_PROMPT_WRAPPED = $true
    function global:Prompt {
        Invoke-MyEnvAutoSwitch
        if ($global:_MYENV_ORIG_PROMPT) {
            & $global:_MYENV_ORIG_PROMPT
        } else {
            "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
        }
    }
}
