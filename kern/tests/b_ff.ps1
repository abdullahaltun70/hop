# Zelfde als b_ff.sh, voor Windows. Gebruik: b_ff.ps1 <firefox> <profielmap> <pad> <serverlog>
param($F, $Prof, $Pad, $Log)
$env:MOZ_NO_REMOTE = "1"
$p = Start-Process $F -ArgumentList "--headless","--no-remote","--profile","`"$Prof`"","--screenshot","`"$Prof\..\schermafdruk.png`"","http://127.0.0.1:18732$Pad" -PassThru -NoNewWindow
if (-not $p.WaitForExit(120000)) { Stop-Process -Id $p.Id -Force }
Write-Host "firefox ${Pad}: $(Select-String -Path $Log -Pattern "^$([regex]::Escape($Pad))`t" | Select-Object -First 1)"
