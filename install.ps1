# =====================================================================
#  Renstek Server kurulumu — Windows 10 / 11 / Windows Server 2019+
#  Mini PC, kasa bilgisayarı veya Windows sunucu için.
#
#  Kullanım: PowerShell'i "Yönetici olarak çalıştır" ile açın ve yapıştırın:
#     irm https://raw.githubusercontent.com/tunagirit/renstek-server/main/install.ps1 | iex
#
#  Tekrar çalıştırmak güvenlidir: uygulamaları günceller, verilere dokunmaz.
#  Ayarlar (isteğe bağlı, komuttan önce):  $env:PORT = '8080';  $env:RENSTEK_DIR = 'D:\Renstek'
# =====================================================================
& {
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Dir   = if ($env:RENSTEK_DIR) { $env:RENSTEK_DIR } else { Join-Path $env:SystemDrive 'Renstek' }
$Port  = if ($env:PORT) { [int]$env:PORT } else { 3000 }
$Repos = 'renstek-server', 'renstek-pms', 'renstek-pos', 'renstek-posm'
$Task  = 'Renstek Server'
$Data  = Join-Path $Dir 'data'

function Say($t)  { Write-Host "`n> $t" -ForegroundColor DarkYellow }
function Fail($t) { Write-Host "`nX $t" -ForegroundColor Red; throw $t }
function Get-Text($url) { (Invoke-WebRequest -Uri $url -UseBasicParsing).Content }

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { Write-Host "PowerShell'i 'Yönetici olarak çalıştır' ile açıp komutu tekrar yapıştırın." -ForegroundColor Red; return }

New-Item -ItemType Directory -Force -Path $Dir, $Data | Out-Null
$tmp = Join-Path $Dir ('.tmp-' + [guid]::NewGuid().ToString('N'))   # aynı sürücüde: Move-Item sürücüler arası klasör taşıyamaz
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
  # ---------- çalışan sunucuyu durdur (güncelleme için) ----------
  Stop-ScheduledTask -TaskName $Task -ErrorAction SilentlyContinue
  Get-CimInstance Win32_Process -Filter "Name='node.exe' OR Name='cmd.exe'" |
    Where-Object { $_.CommandLine -and ($_.CommandLine -like "*$Dir\renstek-server\server.js*" -or $_.CommandLine -like "*$Dir\renstek-start.cmd*") } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

  # ---------- Node.js 22.13+ ----------
  Say 'Node.js kontrol ediliyor'
  function Test-Node($exe) {
    try { $v = (& $exe -p 'process.versions.node' 2>$null); $p = "$v".Trim().Split('.'); return ([int]$p[0] -gt 22) -or ([int]$p[0] -eq 22 -and [int]$p[1] -ge 13) } catch { return $false }
  }
  $node = $null
  $own = Join-Path $Dir 'node\node.exe'
  $sys = Get-Command node.exe -ErrorAction SilentlyContinue
  if ($sys -and (Test-Node $sys.Source)) { $node = $sys.Source }
  elseif ((Test-Path $own) -and (Test-Node $own)) { $node = $own }
  else {
    $arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    Say "Node.js 22 indiriliyor (nodejs.org, win-$arch)"
    $base = 'https://nodejs.org/dist/latest-v22.x'
    $sums = Get-Text "$base/SHASUMS256.txt"
    $m = [regex]::Match($sums, "([0-9a-f]{64})\s+(node-v22\.[0-9.]+-win-$arch\.zip)")
    if (-not $m.Success) { Fail "Node.js indirme dosyası bulunamadı (win-$arch)." }
    $zip = Join-Path $tmp $m.Groups[2].Value
    Invoke-WebRequest -Uri "$base/$($m.Groups[2].Value)" -OutFile $zip -UseBasicParsing
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $m.Groups[1].Value.ToUpper()) { Fail 'Node.js dosyası doğrulanamadı (SHA-256).' }
    Expand-Archive $zip -DestinationPath (Join-Path $tmp 'node') -Force
    $nodeDir = Join-Path $Dir 'node'
    if (Test-Path $nodeDir) { Remove-Item $nodeDir -Recurse -Force }
    Move-Item (Get-ChildItem (Join-Path $tmp 'node') -Directory | Select-Object -First 1).FullName $nodeDir
    $node = $own
  }
  if (-not (Test-Node $node)) { Fail 'Node.js 22.13 veya üstü kurulamadı.' }
  Write-Host "Node.js $(& $node -v)  ($node)"

  # ---------- uygulamalar ----------
  Say "Uygulamalar indiriliyor: $Dir"
  foreach ($r in $Repos) {
    $zip = Join-Path $tmp "$r.zip"
    Invoke-WebRequest -Uri "https://codeload.github.com/tunagirit/$r/zip/refs/heads/main" -OutFile $zip -UseBasicParsing
    Expand-Archive $zip -DestinationPath (Join-Path $tmp $r) -Force
    $dest = Join-Path $Dir $r
    $new = -not (Test-Path $dest)
    if (-not $new) { Remove-Item $dest -Recurse -Force }
    Move-Item (Join-Path $tmp "$r\$r-main") $dest
    Write-Host ($(if ($new) { 'indirildi:   ' } else { 'güncellendi: ' }) + $r)
  }

  # ---------- açılışta otomatik başlatma (Görev Zamanlayıcı) ----------
  Say 'Açılışta otomatik başlatma ayarlanıyor'
  $start = Join-Path $Dir 'renstek-start.cmd'
  @(
    '@echo off',
    'rem Renstek Server - Gorev Zamanlayici bu dosyayi acilista calistirir; sunucu kapanirsa 3 sn sonra yeniden acar.',
    "set PORT=$Port",
    "set APPS_DIR=$Dir",
    "set DATA_DIR=$Data",
    "cd /d `"$Dir\renstek-server`"",
    ':loop',
    "`"$node`" --disable-warning=ExperimentalWarning `"$Dir\renstek-server\server.js`" >> `"$Data\renstek.log`" 2>&1",
    'ping -n 4 127.0.0.1 >nul',
    'goto loop'
  ) | Set-Content -Path $start -Encoding ASCII
  $action    = New-ScheduledTaskAction -Execute $start -WorkingDirectory $Dir
  $trigger   = New-ScheduledTaskTrigger -AtStartup
  $principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
  $settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable `
                 -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1)
  Register-ScheduledTask -TaskName $Task -Action $action -Trigger $trigger -Principal $principal -Settings $settings `
    -Description 'Renstek PMS, POS ve POSM için yerel sunucu' -Force | Out-Null
  Start-ScheduledTask -TaskName $Task

  # ---------- güvenlik duvarı ve uyku ----------
  Remove-NetFirewallRule -DisplayName $Task -ErrorAction SilentlyContinue
  New-NetFirewallRule -DisplayName $Task -Direction Inbound -Protocol TCP -LocalPort $Port -Action Allow -Profile Any -RemoteAddress LocalSubnet | Out-Null
  Write-Host "Güvenlik duvarı: $Port/tcp yerel ağa açıldı"
  powercfg /change standby-timeout-ac 0 | Out-Null
  powercfg /change hibernate-timeout-ac 0 | Out-Null
  Write-Host 'Güç ayarı: prize takılıyken uyku kapatıldı (sunucu kesintisiz çalışsın diye)'

  # ---------- kontrol ----------
  $ok = $false
  for ($i = 0; $i -lt 30 -and -not $ok; $i++) {
    Start-Sleep -Milliseconds 500
    try { Invoke-WebRequest -Uri "http://127.0.0.1:$Port/api/health" -UseBasicParsing -TimeoutSec 2 | Out-Null; $ok = $true } catch {}
  }
  if (-not $ok) { Fail "Sunucu yanıt vermiyor. Ayrıntı: $Data\renstek.log" }

  Say 'Renstek Server çalışıyor'
  Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } |
    ForEach-Object { Write-Host "  http://$($_.IPAddress):$Port/" }
  Write-Host "  http://$($env:COMPUTERNAME.ToLower()):$Port/"
  Write-Host ''
  Write-Host 'Kasa, telefon ve bilgisayarlar bu sunucuyla aynı ağdayken yukarıdaki adreslerden birini açın.'
  Write-Host 'Öneri: modem arayüzünden bu bilgisayara sabit IP (DHCP rezervasyonu) verin; adres hiç değişmez.'
  Write-Host "Veriler: $Data   ·   Günlük: $Data\renstek.log"
}
finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
}
