@echo off
if not exist ".\parsed_demos\" mkdir .\parsed_demos
for /f %%f in ('dir /b .\dataset\*.dem') do (
	if exist .\parsed_demos\%%~nf.json (
		echo %%f skipped
	) else (
		echo %%~nf
		.\parse\target\debug\parse.exe ./dataset/%%f
	)
	echo:
)
if not exist ".\targeted_demos\" mkdir .\targeted_demos
python ./py_script/main.py

pause

