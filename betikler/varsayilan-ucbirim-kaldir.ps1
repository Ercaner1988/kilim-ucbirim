# Varsayılan uçbirimi Windows Konsol Ana Bilgisayarı'na döndürür ve Kilim COM kaydını siler.
$conhost = '{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}'
New-Item 'HKCU:\Console\%%Startup' -Force | Out-Null
Set-ItemProperty 'HKCU:\Console\%%Startup' DelegationConsole $conhost
Set-ItemProperty 'HKCU:\Console\%%Startup' DelegationTerminal $conhost
Remove-Item 'HKCU:\Software\Classes\CLSID\{BF8236FD-E100-494A-AD2A-C6A48F11FAF8}' -Recurse -ErrorAction SilentlyContinue
'Varsayılan uçbirim: Windows Konsol Ana Bilgisayarı. Kilim devralma kaydı silindi.'
