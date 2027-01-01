$ErrorActionPreference = "Stop"

$PdfiumVersion = "8179"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = Split-Path -Parent $ScriptDir
$DestDir = Join-Path $RootDir "target\pdfium"
$DllPath = Join-Path $DestDir "pdfium.dll"

if (Test-Path $DllPath) {
    Write-Host "PDFium already installed at $DllPath"
    exit 0
}

$Arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
switch ($Arch) {
    "X64" { $Asset = "pdfium-win-x64.tgz" }
    "Arm64" { $Asset = "pdfium-win-arm64.tgz" }
    default { throw "Unsupported Windows architecture: $Arch" }
}

$Url = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$PdfiumVersion/$Asset"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("pdfium-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null
New-Item -ItemType Directory -Force -Path $DestDir | Out-Null

try {
    $Archive = Join-Path $TmpDir $Asset
    Write-Host "Downloading $Url..."
    Invoke-WebRequest -Uri $Url -OutFile $Archive -UseBasicParsing
    tar -xzf $Archive -C $TmpDir
    $BinDll = Join-Path $TmpDir "bin\pdfium.dll"
    if (-not (Test-Path $BinDll)) {
        $Found = Get-ChildItem -Path $TmpDir -Recurse -Filter "pdfium.dll" | Select-Object -First 1
        if (-not $Found) { throw "Could not locate pdfium.dll in archive" }
        $BinDll = $Found.FullName
    }
    Copy-Item -Path $BinDll -Destination $DllPath -Force
    $License = Join-Path $TmpDir "LICENSE"
    if (Test-Path $License) {
        Copy-Item -Path $License -Destination (Join-Path $DestDir "PDFIUM-LICENSE") -Force
    }
    Write-Host "Installed $DllPath"
} finally {
    Remove-Item -Recurse -Force -Path $TmpDir -ErrorAction SilentlyContinue
}
