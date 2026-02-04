@echo off
REM SLIM-CHAIN Demo Script (Windows)
REM Demonstrates the blockchain network with FRUX-AUDIT integration

echo.
echo ======================================================
echo           SLIM-CHAIN Multi-Node Demo
echo        AI-Native Blockchain with SLIM-RPC Protocol
echo ======================================================
echo.

REM Navigate to TOON-HUB root
cd /d "%~dp0..\..\"

echo Starting SLIM-CHAIN network...
echo.

docker-compose -f docker-compose.slim-chain.yml up -d

echo.
echo Waiting for nodes to initialize (15 seconds)...
timeout /t 15 /nobreak >nul

echo.
echo Checking node health...
echo.

echo Node 1 (8545):
curl -s http://localhost:8545/health
echo.

echo Node 2 (8546):
curl -s http://localhost:8546/health
echo.

echo Node 3 (8547):
curl -s http://localhost:8547/health
echo.

echo Observer (8548):
curl -s http://localhost:8548/health
echo.

echo.
echo Chain Information:
curl -s http://localhost:8545/chain/info
echo.

echo.
echo ======================================================
echo.
echo Network is running!
echo.
echo Endpoints:
echo   Node 1 (Validator): http://localhost:8545
echo   Node 2 (Validator): http://localhost:8546
echo   Node 3 (Validator): http://localhost:8547
echo   Observer Node:      http://localhost:8548
echo.
echo FRUX-AUDIT API:         http://localhost:3100
echo.
echo Commands:
echo   Stop:  docker-compose -f docker-compose.slim-chain.yml down
echo   Logs:  docker-compose -f docker-compose.slim-chain.yml logs -f
echo.
echo ======================================================
echo.
pause
