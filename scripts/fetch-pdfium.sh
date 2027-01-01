#!/usr/bin/env bash
set -euo pipefail

PDFIUM_VERSION="8179"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
DEST_DIR="${ROOT_DIR}/target/pdfium"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}" in
  Linux)
    case "${ARCH}" in
      x86_64|amd64) ASSET="pdfium-linux-x64.tgz"; LIB_NAME="libpdfium.so" ;;
      aarch64|arm64) ASSET="pdfium-linux-arm64.tgz"; LIB_NAME="libpdfium.so" ;;
      *) echo "Unsupported Linux arch: ${ARCH}" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "${ARCH}" in
      arm64) ASSET="pdfium-mac-arm64.tgz"; LIB_NAME="libpdfium.dylib" ;;
      x86_64) ASSET="pdfium-mac-x64.tgz"; LIB_NAME="libpdfium.dylib" ;;
      *) echo "Unsupported macOS arch: ${ARCH}" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "Unsupported OS: ${OS}. Use scripts/fetch-pdfium.ps1 on Windows." >&2
    exit 1
    ;;
esac

if [[ -f "${DEST_DIR}/${LIB_NAME}" ]]; then
  echo "PDFium already installed at ${DEST_DIR}/${LIB_NAME}"
  exit 0
fi

URL="https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F${PDFIUM_VERSION}/${ASSET}"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

mkdir -p "${DEST_DIR}"
echo "Downloading ${URL}..."
curl -fL --retry 3 --retry-delay 2 "${URL}" -o "${TMP_DIR}/${ASSET}"
tar -xzf "${TMP_DIR}/${ASSET}" -C "${TMP_DIR}"

if [[ -f "${TMP_DIR}/lib/${LIB_NAME}" ]]; then
  cp "${TMP_DIR}/lib/${LIB_NAME}" "${DEST_DIR}/${LIB_NAME}"
else
  FOUND="$(find "${TMP_DIR}" -name "${LIB_NAME}" | head -n 1 || true)"
  if [[ -z "${FOUND}" ]]; then
    echo "Could not locate ${LIB_NAME} in archive" >&2
    exit 1
  fi
  cp "${FOUND}" "${DEST_DIR}/${LIB_NAME}"
fi

# Also preserve LICENSE if present
if [[ -f "${TMP_DIR}/LICENSE" ]]; then
  cp "${TMP_DIR}/LICENSE" "${DEST_DIR}/PDFIUM-LICENSE"
fi

echo "Installed ${DEST_DIR}/${LIB_NAME}"
ls -lh "${DEST_DIR}/${LIB_NAME}"
