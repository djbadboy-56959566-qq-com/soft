param(
    [string]$Exe = "UNG220Z.exe"
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch {}

$Thumb = "EA3DF6BA923D90569A75C67F98A890F8DC45DFD8"
$Root  = Split-Path -Parent $MyInvocation.MyCommand.Path
$Path  = if ([IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $Root $Exe }

function Write-Step($n, $total, $msg) { "  [$n/$total] $msg" }

"- UNG220Z 代码签名 -"

Write-Step 1 4 "检查证书 $Thumb …"
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Thumbprint -eq $Thumb }
if (-not $cert) {
    "  证书不在 CurrentUser\My 里，私钥已丢失，无法签名。"
    "  重新生成一套：见 使用说明.txt「数字签名」一节。"
    exit 1
}
if (-not (Test-Path $Path)) { "  找不到文件：$Path"; exit 1 }
"  OK  Subject=$($cert.Subject)  到期=$($cert.NotAfter.ToString('yyyy-MM-dd'))"

Write-Step 2 4 "定位 signtool.exe …"
$candidates = @(
    (Join-Path $Root "tools\signtool.exe"),
    "$env:TEMP\sdktools\bin\10.0.28000.0\x64\signtool.exe",
    "$env:ProgramFiles\Windows Kits\10\bin\10.0.28000.0\x64\signtool.exe"
)
$candidates += Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending | ForEach-Object { Join-Path $_.FullName "x64\signtool.exe" }
$candidates += (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
$signtool = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $signtool) {
    "  未找到 signtool.exe。"
    "  取一个：https://www.nuget.org/api/v2/package/Microsoft.Windows.SDK.BuildTools"
    "  解压后把 bin\10.*\x64\signtool.exe 放到 $env:TEMP\sdktools\bin\10.0.28000.0\x64\"
    exit 1
}
"  OK  $signtool"

Write-Step 3 4 "签名（SHA-256 + RFC3161 时间戳）…"
& $signtool sign /sha1 $Thumb /fd sha256 /td sha256 /tr "http://timestamp.digicert.com" $Path | Out-Null
if ($LASTEXITCODE -ne 0) { "  签名失败，检查网络（时间戳服务器需要联网）"; exit 1 }

Write-Step 4 4 "校验 …"
& $signtool verify /pa $Path | Out-Null
if ($LASTEXITCODE -ne 0) { "  校验未通过"; exit 1 }

$s = Get-AuthenticodeSignature $Path
""
"  文件    : $Path"
"  状态    : $($s.Status)"
"  发布者  : $($s.SignerCertificate.Subject)"
"  指纹    : $($s.SignerCertificate.Thumbprint)"
$tsText = if ($s.TimeStamperCertificate) { $s.TimeStamperCertificate.Subject } else { "无" }
"  时间戳  : $tsText"
exit 0
