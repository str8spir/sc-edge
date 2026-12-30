@echo off
rem Downloads the recogniser for typing by voice in SC Edge (about 680 MB) into ..\sc-user\voice\dictation.
rem Parakeet TDT 0.6B v2 by NVIDIA, CC BY 4.0, as prepared by the sherpa-onnx project: https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8
rem sherpa-onnx 2.0.4, Apache 2.0: https://github.com/k2-fsa/sherpa-onnx  -  to undo, delete that folder.
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
 "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue';" ^
 "$to=Join-Path (Split-Path -Parent ('%~dp0'.TrimEnd('\'))) 'sc-user\voice\dictation'; $tmp=Join-Path $to 'download'; New-Item -ItemType Directory -Force $tmp | Out-Null;" ^
 "function get($url,$name,$sum){ $f=Join-Path $tmp $name; if(-not (Test-Path $f)){ Write-Host ('Downloading '+$name); & curl.exe -fL --retry 3 --progress-bar -o $f $url; if($LASTEXITCODE -ne 0){ throw ($name+' could not be downloaded.') } }; if((Get-FileHash $f -Algorithm SHA256).Hash -ne $sum){ Remove-Item $f; throw ($name+' is not the file that was tested. Nothing was installed from it. Run this again to try once more.') } }" ^
 "$m='https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/c71fb9dd741f3f98f5149db796c59affd29341f3/';" ^
 "get 'https://files.pythonhosted.org/packages/17/1c/c257f40d17c228c627961f7d65fbb2aa4397c7393cb6779b99eeb32f9947/sherpa_onnx_core-2.0.4-py3-none-win_amd64.whl' 'sherpa.zip' 'c4ae7a06bedc35b52f1278c2dbddd5d33758ae0573a11357bcf87577c8502574';" ^
 "get ($m+'tokens.txt') 'tokens.txt' 'ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d';" ^
 "get ($m+'bpe.vocab') 'bpe.vocab' '23286427234a08393da0a6511bbccaf8edab3dc77378279d8b129137a235dbbb';" ^
 "get ($m+'decoder.int8.onnx') 'decoder.int8.onnx' '4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41';" ^
 "get ($m+'joiner.int8.onnx') 'joiner.int8.onnx' '77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428';" ^
 "get ($m+'encoder.int8.onnx') 'encoder.int8.onnx' '928beda4b0aeebed5f577a60d7047a798228073fc3d32782ed3e7526f5760353';" ^
 "$x=Join-Path $tmp 'sherpa'; Expand-Archive -Force (Join-Path $tmp 'sherpa.zip') $x; foreach($d in 'sherpa-onnx-c-api.dll','onnxruntime.dll'){ Copy-Item (Join-Path $x ('sherpa_onnx\lib\'+$d)) $to -Force };" ^
 "foreach($f in 'tokens.txt','bpe.vocab','decoder.int8.onnx','joiner.int8.onnx','encoder.int8.onnx'){ Move-Item -Force (Join-Path $tmp $f) $to }; Remove-Item -Recurse -Force $tmp; Write-Host ('Done: '+$to+'. No restart needed.')"
pause
