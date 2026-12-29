# Makes the download: Cairrin.zip in target\package, from a release build without this PC's folders in it.
#   scripts\pack.ps1            builds and packs
#   scripts\pack.ps1 -NoBuild   packs what is in target\release
param([switch]$NoBuild)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$release = Join-Path $root "target\release"
if (-not $NoBuild) {
    # The programs name the source files they were built from (in messages about a crash), and with them the user's folder. The names
    # are cut short. (RUSTFLAGS takes the place of .cargo\config.toml's flags: the C runtime is named here again.)
    $env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE\.cargo=cargo --remap-path-prefix=$env:USERPROFILE\.rustup=rustup --remap-path-prefix=$root=cairrin"
    Push-Location $root
    try { cargo build --release --locked -p rf-app -p rf-dialog -p rf-launcher; if ($LASTEXITCODE -ne 0) { throw "The build failed." } }
    finally { Pop-Location; Remove-Item Env:RUSTFLAGS }
}
$package = Join-Path $root "target\package"
$folder = Join-Path $package "Cairrin"
Remove-Item $package -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $folder -Force | Out-Null
$files = @("cairrin.exe", "directlook.exe", "rustyfiles_dialog.dll") | ForEach-Object { Join-Path $release $_ }
foreach ($f in $files) {
    # (the user's folder in a program that is given to others: said here, not found by them)
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f))
    if ($text.IndexOf("Users\$env:USERNAME", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$f names this PC's user folder." }
}
Copy-Item $files $folder
Copy-Item (Join-Path $root "scripts\install.ps1"), (Join-Path $root "THIRD-PARTY-NOTICES.md") $folder
Copy-Item (Join-Path $root "LICENSE") (Join-Path $folder "LICENSE.txt")
Copy-Item (Join-Path $root "packaging\zip\*") $folder
$zip = Join-Path $package "Cairrin.zip"
Compress-Archive $folder $zip -CompressionLevel Optimal
"{0}  {1:n1} MB  SHA-256 {2}" -f $zip, ((Get-Item $zip).Length / 1MB), (Get-FileHash $zip).Hash
