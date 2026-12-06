# Instala Estudio para el usuario actual: copia estudio.exe y lo añade al PATH.
$dest = Join-Path $env:LOCALAPPDATA 'Programs\Estudio'
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'estudio.exe') $dest -Force

$path = [Environment]::GetEnvironmentVariable('Path', 'User')
if (($path -split ';') -notcontains $dest) {
    [Environment]::SetEnvironmentVariable('Path', "$path;$dest", 'User')
}
Write-Host "Estudio instalado en $dest"
Write-Host 'Abre una terminal nueva y prueba:  estudio nuevo "$env:USERPROFILE\Desktop\mi-beat"'
