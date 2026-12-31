@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"
echo Once calisan Boru oturumunu sistem tepsisinden kapatin.
echo Tailscale Serve adresi ornegi: https://pc.ornek.ts.net
powershell.exe -NoProfile -Command ^
  "$ErrorActionPreference='Stop'; $url=(Read-Host 'PC HTTPS adresi (yerel test icin bos birak)').Trim().TrimEnd('/').ToLowerInvariant(); $opts=@('gui','--phone','--phone-voice','--phone-inbox',(Join-Path $env:USERPROFILE 'Boru-Gelen')); if($env:BORU_VISUAL_PANEL -eq '1'){$opts+='--vision'}; if($url){if($url -notmatch '^https://[a-z0-9.-]+\.ts\.net$'){throw 'Gecersiz Tailscale adresi'}; $opts+=@('--phone-origin',$url)}; if((Read-Host 'Ozel cihazlari 30 gun hatirlamaya izin verilsin mi? [e/H]') -eq 'e'){$opts+=@('--phone-trust',(Join-Path $env:LOCALAPPDATA 'Boru-telefonlar.json'))}; if((Read-Host 'Telefondan PC kapatmaya izin verilsin mi? [e/H]') -eq 'e'){$opts+='--phone-power'}; & .\BörüAI.exe @opts; exit $LASTEXITCODE"
pause
