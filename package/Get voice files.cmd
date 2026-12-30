@echo off
rem Downloads the offline speech recogniser for SC Edge voice commands (about 55 MB) into ..\sc-user\voice.
rem Vosk, Apache 2.0: https://alphacephei.com/vosk  -  to undo, delete that folder.
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
 "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue';" ^
 "$to=Join-Path (Split-Path -Parent ('%~dp0'.TrimEnd('\'))) 'sc-user\voice'; $tmp=Join-Path $to 'download'; New-Item -ItemType Directory -Force $tmp | Out-Null;" ^
 "function get($url,$name,$sum){ $f=Join-Path $tmp $name; Write-Host ('Downloading '+$name); Invoke-WebRequest $url -OutFile $f; if((Get-FileHash $f -Algorithm SHA256).Hash -ne $sum){ throw ($name+' is not the file that was tested. Nothing was installed from it.') }; Expand-Archive -Force $f $tmp }" ^
 "get 'https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip' 'vosk-win64-0.3.45.zip' 'f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b';" ^
 "get 'https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip' 'vosk-model-small-en-us-0.15.zip' '30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498';" ^
 "Copy-Item (Join-Path $tmp 'vosk-win64-0.3.45\*.dll') $to -Force; $m=Join-Path $to 'vosk-model-small-en-us-0.15'; if(Test-Path $m){Remove-Item -Recurse -Force $m}; Move-Item (Join-Path $tmp 'vosk-model-small-en-us-0.15') $to; Remove-Item -Recurse -Force $tmp; Write-Host ('Done: '+$to)"
pause
