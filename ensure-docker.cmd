@echo off
setlocal

where docker >nul 2>&1
if errorlevel 1 (
    echo [LOI] Khong tim thay lenh Docker.
    echo Cai Docker Desktop roi mo lai terminal nay.
    exit /b 1
)

docker info >nul 2>&1
if not errorlevel 1 exit /b 0

set "DOCKER_DESKTOP="
if exist "%ProgramFiles%\Docker\Docker\Docker Desktop.exe" set "DOCKER_DESKTOP=%ProgramFiles%\Docker\Docker\Docker Desktop.exe"
if not defined DOCKER_DESKTOP if exist "%ProgramFiles(x86)%\Docker\Docker\Docker Desktop.exe" set "DOCKER_DESKTOP=%ProgramFiles(x86)%\Docker\Docker\Docker Desktop.exe"

if defined DOCKER_DESKTOP (
    echo Docker Engine chua san sang. Dang khoi dong Docker Desktop...
    start "" "%DOCKER_DESKTOP%"
) else (
    echo [LOI] Khong tim thay Docker Desktop tren may nay.
    echo Cai Docker Desktop hoac mo ung dung Docker Desktop thu cong.
    exit /b 1
)

set /a waited=0
:wait_for_docker
docker info >nul 2>&1
if not errorlevel 1 (
    echo Docker Engine da san sang.
    exit /b 0
)

if %waited% geq 120 (
    echo [LOI] Docker Engine van chua khoi dong sau 120 giay.
    echo Mo Docker Desktop va cho den khi hien "Engine running", sau do thu lai.
    exit /b 1
)

set /a waited+=2
timeout /t 2 /nobreak >nul
goto wait_for_docker
