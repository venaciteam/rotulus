@echo off
rem Compilation de Rotulus avec la reconnaissance sur carte graphique NVIDIA.
rem Prerequis : Visual Studio Build Tools (C++), CUDA Toolkit 12.9, CMake.
rem
rem   build-cuda.cmd [options de cargo]   compile target\release\rotulus.exe
rem   build-cuda.cmd tests                lance les tests (sans CUDA)
rem
rem Noyaux de calcul compiles pour la generation 8.0 (CUDA_COMPUTE_CAP=80) :
rem toutes les cartes NVIDIA depuis les RTX 30. Seule cudart64_12.dll (0,6 Mo)
rem est copiee a cote du programme : elle est chargee des le demarrage. Les
rem autres bibliotheques CUDA (cuBLAS, cuRAND), Rotulus les telecharge au
rem premier lancement dans %LOCALAPPDATA%\Rotulus\cuda-12.9.
rem Changer CUDA_COMPUTE_CAP ne suffit pas a recompiler les noyaux :
rem cargo clean -p candle-kernels --release avant.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
if not defined CUDA_PATH set "CUDA_PATH=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v12.9"
set "PATH=%CUDA_PATH%\bin;C:\Program Files\CMake\bin;%PATH%"
if not defined CUDA_COMPUTE_CAP set CUDA_COMPUTE_CAP=80
cd /d "%~dp0"
if /i "%~1"=="tests" goto tests
cargo build --release %*
if errorlevel 1 exit /b 1
xcopy /D /Y /Q "%CUDA_PATH%\bin\cudart64_12.dll" "%~dp0target\release\" >nul
exit /b %errorlevel%

rem Hors d'un bloc entre parentheses : %errorlevel% y serait lu avant les tests, et un echec passerait inapercu.
:tests
cargo test --release --locked --no-default-features
exit /b %errorlevel%
