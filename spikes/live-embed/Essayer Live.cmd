@echo off
rem Spike of Levelsmith's Live view: a place of the game running inside a host window, the way the Godot editor
rem embeds its running game (Godot started with --wid).
rem Optional argument: the place's folder under godot\ateliers, for example dedale\g-creux-des-verriers
rem (default assemblage_tuiles\moulin-de-la-basse-vive). Every such folder holds a Visiter.tscn.
setlocal
set "GAME=%USERPROFILE%\Documents\GitHub\advanced-roguelike-prototype"
if defined LEVELSMITH_PROJECT set "GAME=%LEVELSMITH_PROJECT%"
set "PLACE=%~1"
if "%PLACE%"=="" set "PLACE=assemblage_tuiles\moulin-de-la-basse-vive"
set "PLACE=%PLACE:\=/%"
if not exist "%GAME%\godot\ateliers\%PLACE%\Visiter.tscn" (
  echo No Visiter.tscn in %GAME%\godot\ateliers\%PLACE%
  pause
  exit /b 1
)
call "%GAME%\outils\godot\godot-engine.cmd" EXE editor
if not exist "%EXE%" (
  echo Godot not found: %EXE%
  pause
  exit /b 1
)
start "" pythonw -X utf8 -B "%~dp0host.py" --godot "%EXE%" --project "%GAME%\godot" ^
  --scene "res://ateliers/%PLACE%/Visiter.tscn" --out "%TEMP%\levelsmith-live-spike" ^
  --interactive --player --limit 0
