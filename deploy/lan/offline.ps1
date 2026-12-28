[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)][string]$LanIP,
    [Parameter(Position = 1)][ValidateSet('postfix', 'stalwart')][string]$Engine = 'postfix'
)
$ErrorActionPreference = 'Stop'
$parsed = [System.Net.IPAddress]::Parse($LanIP)
if ($parsed.ToString() -cne $LanIP -or $LanIP -notmatch '^(10\.|172\.(1[6-9]|2[0-9]|3[01])\.|192\.168\.|127\.0\.0\.1$)') {
    throw 'Use a private IPv4 address or 127.0.0.1.'
}
function Invoke-MailDocker {
    & docker @args
    if ($LASTEXITCODE -ne 0) { throw "Docker exited with status $LASTEXITCODE" }
}
$cfg = 'compose.yml'
$project = 'enterprise-mail-lan'
if ($Engine -eq 'stalwart') { $cfg = 'compose.stalwart.yml'; $project += '-stalwart' }
$envFile = "$Engine.env"
$values = [ordered]@{
    LAN_IP = $LanIP
    RUST_MAIL_PROJECT = $project
    RUST_MAIL_PORT = '24183'
    RUST_WEBMAIL_PORT = '28098'
    STALWART_DOMAIN = 'office.test'
}
foreach ($key in @('RUST_MAIL_PROJECT','RUST_MAIL_PORT','RUST_WEBMAIL_PORT','STALWART_DOMAIN')) {
    $value = [Environment]::GetEnvironmentVariable($key)
    if ($value) {
        if ($value -cnotmatch '^[a-z0-9_.-]+$') { throw "Invalid $key" }
        $values[$key] = $value
    }
}
foreach ($port in $values.RUST_MAIL_PORT, $values.RUST_WEBMAIL_PORT) {
    if ($port -notmatch '^[0-9]{1,5}$' -or [int]$port -lt 1 -or [int]$port -gt 65535) { throw 'Invalid HTTPS port' }
}
if ([int]$values.RUST_MAIL_PORT -eq [int]$values.RUST_WEBMAIL_PORT) { throw 'Choose distinct HTTPS ports.' }
$prior = $env:LAN_IP
Push-Location -LiteralPath $PSScriptRoot
try {
    $env:LAN_IP = $LanIP
    $expected = ((Get-Content -LiteralPath images.sha256 -Raw).Trim() -split ' ')[0]
    if ((Get-FileHash -LiteralPath images.tar -Algorithm SHA256).Hash -ne $expected) { throw 'Image checksum mismatch.' }
    Invoke-MailDocker image load --input images.tar
    $values.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content -LiteralPath $envFile -Encoding ascii
    $base = @('compose', '-p', $values.RUST_MAIL_PROJECT, '--env-file', $envFile, '-f', $cfg)
    Invoke-MailDocker @base config --quiet
    Invoke-MailDocker @base up -d --no-build --pull never --wait --wait-timeout 300
    Invoke-MailDocker @base exec -T gateway nginx -s reload
    Invoke-MailDocker @base cp gateway:/tls/ca.crt "$project-ca.crt"
    Write-Output "Admin https://$($LanIP):$($values.RUST_MAIL_PORT)"
    Write-Output "Webmail https://$($LanIP):$($values.RUST_WEBMAIL_PORT)"
    Write-Output "LAN CA $project-ca.crt"
    Write-Output "Initial admin credential: docker compose -p $($values.RUST_MAIL_PROJECT) --env-file $envFile -f $cfg exec -T api cat /run/keys/admin"
} finally {
    $env:LAN_IP = $prior
    Pop-Location
}
