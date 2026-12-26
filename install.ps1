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
$Repos = 'renstek-server', 'renstek-pms', 'renstek-pmsm', 'renstek-pos', 'renstek-posm', 'renstek-menu'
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
  Get-CimInstance Win32_Process -Filter "Name='node.exe' OR Name='cmd.exe' OR Name='renstek-server.exe'" |
    Where-Object { $_.CommandLine -and ($_.CommandLine -like "*$Dir\renstek-server\*" -or $_.CommandLine -like "*$Dir\renstek-start.cmd*") } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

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

  # ---------- sunucu programı (tek dosya) ----------
  Say 'Sunucu programı indiriliyor'
  $rel = 'https://github.com/tunagirit/renstek-server/releases/latest/download'
  $exe = Join-Path $Dir 'renstek-server\renstek-server.exe'
  $new = Join-Path $tmp 'renstek-server.exe'
  Invoke-WebRequest -Uri "$rel/renstek-server-windows-x64.exe" -OutFile $new -UseBasicParsing
  $sums = Get-Text "$rel/SHA256SUMS"
  $m = [regex]::Match($sums, '([0-9a-f]{64})\s+renstek-server-windows-x64\.exe')
  if (-not $m.Success -or (Get-FileHash $new -Algorithm SHA256).Hash -ne $m.Groups[1].Value.ToUpper()) { Fail 'Sunucu programı doğrulanamadı (SHA-256).' }
  Move-Item $new $exe -Force
  Write-Host "Renstek Server $(& $exe --version)"

  # ---------- cihaz uygulamaları (APK / Windows kurulumları) → sunucunun ana sayfasından indirilir ----------
  $dl = Join-Path $Data 'downloads'
  New-Item -ItemType Directory -Force -Path $dl | Out-Null
  foreach ($r in 'pms', 'pmsm', 'pos', 'posm', 'launcher') {
    try { $rel2 = Invoke-RestMethod -Uri "https://api.github.com/repos/tunagirit/renstek-$r/releases/latest" -UseBasicParsing } catch { continue }
    $assets = @($rel2.assets | Where-Object { $_.name -match '\.(apk|exe|msi|dmg|AppImage|deb)$' })
    foreach ($a in $assets) {
      $f = Join-Path $dl $a.name
      if (-not (Test-Path $f)) { Invoke-WebRequest -Uri $a.browser_download_url -OutFile $f -UseBasicParsing; Write-Host "uygulama:    $($a.name)" }
    }
    Get-ChildItem $dl -Filter "renstek-$r-*" | Where-Object { $assets.name -notcontains $_.Name } | Remove-Item -Force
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
    "`"$exe`" >> `"$Data\renstek.log`" 2>&1",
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
  New-NetFirewallRule -DisplayName $Task -Direction Inbound -Protocol TCP -LocalPort $Port, 3001 -Action Allow -Profile Any -RemoteAddress LocalSubnet | Out-Null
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
