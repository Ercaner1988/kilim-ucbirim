# Kilim Uçbirim'i Windows varsayılan uçbirimi yapar (yalnız HKCU; yönetici gerekmez).
# Geri almak için: betikler\varsayilan-ucbirim-kaldir.ps1
param([string]$Exe = "$HOME\Desktop\mcp-tools\kilim-ucbirim\kilim-ucbirim.exe")
$ErrorActionPreference = 'Stop'
$clsid      = '{BF8236FD-E100-494A-AD2A-C6A48F11FAF8}'  # ucbirim-devralma CLSID_KILIM_METIN
$openConsole = '{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}' # Windows Terminal OpenConsole
if (-not (Test-Path $Exe)) { throw "Kilim bulunamadı: $Exe" }
if (-not (Get-AppxPackage Microsoft.WindowsTerminal)) {
    throw 'Windows Terminal kurulu değil: devralmanın konsol tarafı (OpenConsole) ve proxy/stub ondan gelir.'
}
$yedek = "$env:LOCALAPPDATA\kilim-ucbirim\console-startup-$(Get-Date -f yyyyMMdd-HHmmss).reg"
New-Item -ItemType Directory (Split-Path $yedek) -Force | Out-Null
reg export 'HKCU\Console\%%Startup' $yedek /y | Out-Null
New-Item "HKCU:\Software\Classes\CLSID\$clsid\LocalServer32" -Force | Out-Null
Set-ItemProperty "HKCU:\Software\Classes\CLSID\$clsid" '(default)' 'Kilim Uçbirim devralma'
Set-ItemProperty "HKCU:\Software\Classes\CLSID\$clsid\LocalServer32" '(default)' "`"$Exe`""
New-Item 'HKCU:\Console\%%Startup' -Force | Out-Null
Set-ItemProperty 'HKCU:\Console\%%Startup' DelegationConsole $openConsole
Set-ItemProperty 'HKCU:\Console\%%Startup' DelegationTerminal $clsid
"Kilim varsayılan uçbirim yapıldı. Önceki ayarın yedeği: $yedek"
