# Ensures the `minici` binary is installed and available on PATH (Windows / PowerShell twin of ensure_minici.sh).
# The bundled installer (scripts/install.sh) is bash-only and rejects Windows, so this builds the same pinned revision with Cargo.
$ErrorActionPreference = 'Stop'

$env:PATH = "$HOME\.local\bin;$HOME\.cargo\bin;$env:PATH"

if (Get-Command minici -ErrorAction SilentlyContinue) {
    minici --version
    exit 0
}

cargo install --locked --git https://github.com/minici-dev/minici-cost-action.git --rev 5c2152f912efcfaf89f82d6cbee3b0dd455a2bba minici
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

minici --version
