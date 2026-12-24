@echo off
setlocal
pushd "%~dp0" || exit /b 4
set "base=resultado-%RANDOM%-%RANDOM%"
diagnostics.exe --repeat 100 --report "%base%.txt" --preview "%base%.bmp"
set "result=%ERRORLEVEL%"
echo.
if %result% LSS 4 echo Relatorio: %base%.txt    Painel: %base%.bmp
if %result% GEQ 4 echo Verifique se a pasta permite gravacao.
echo Testes de PC. Controle, tela e som do PS4 exigem um console.
popd
pause
exit /b %result%
