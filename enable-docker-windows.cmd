@echo off
setlocal

net session >nul 2>&1
if errorlevel 1 (
    echo [CANH BAO] Dang yeu cau quyen Administrator...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo Dang bat Windows virtualization features...
dism /online /enable-feature /featurename:Microsoft-Windows-Subsystem-Linux /all /norestart
if errorlevel 1 goto failed

dism /online /enable-feature /featurename:VirtualMachinePlatform /all /norestart
if errorlevel 1 goto failed

dism /online /enable-feature /featurename:Containers /all /norestart
if errorlevel 1 goto failed

bcdedit /set hypervisorlaunchtype auto >nul
if errorlevel 1 goto failed

where wsl >nul 2>&1
if not errorlevel 1 wsl --update

echo.
echo [XONG] Da bat cac tinh nang can thiet.
echo Khoi dong lai Windows. Neu Docker van bao virtualization disabled,
echo mo BIOS/UEFI va bat Intel VT-x, Intel Virtualization Technology, AMD-V hoac SVM Mode.
pause
exit /b 0

:failed
echo.
echo [LOI] Khong the bat mot hoac nhieu tinh nang virtualization.
echo Hay mo Windows Terminal bang Run as administrator va chay lai:
echo   enable-docker-windows.cmd
pause
exit /b 1
