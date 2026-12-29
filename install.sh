#!/usr/bin/env bash
set -euo pipefail

# FerroIDE Linux Installer (works with prebuilt release binaries, from source, OR standalone web install!)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || pwd)"
INSTALL_BIN="${HOME}/.local/bin"
DESKTOP_DIR="${HOME}/.local/share/applications"
VERSION="${FERRO_VERSION:-latest}"

mkdir -p "${INSTALL_BIN}" "${DESKTOP_DIR}"

if [[ -f "${SCRIPT_DIR}/ferro-ide" && -f "${SCRIPT_DIR}/ferro" ]]; then
    echo "==> Installing prebuilt binaries from ${SCRIPT_DIR}..."
    install -m 755 "${SCRIPT_DIR}/ferro-ide" "${INSTALL_BIN}/ferro-ide"
    install -m 755 "${SCRIPT_DIR}/ferro" "${INSTALL_BIN}/ferro"
elif [[ -f "${SCRIPT_DIR}/target/release/ferro-ide" && -f "${SCRIPT_DIR}/target/release/ferro" ]]; then
    echo "==> Installing built binaries from target/release..."
    install -m 755 "${SCRIPT_DIR}/target/release/ferro-ide" "${INSTALL_BIN}/ferro-ide"
    install -m 755 "${SCRIPT_DIR}/target/release/ferro" "${INSTALL_BIN}/ferro"
elif [[ -f "${SCRIPT_DIR}/crates/ferro-ide/Cargo.toml" ]]; then
    echo "==> Building FerroIDE from source..."
    cd "${SCRIPT_DIR}"
    cargo build --release --workspace
    install -m 755 "${SCRIPT_DIR}/target/release/ferro-ide" "${INSTALL_BIN}/ferro-ide"
    install -m 755 "${SCRIPT_DIR}/target/release/ferro" "${INSTALL_BIN}/ferro"
else
    if [[ "${VERSION}" == "latest" ]]; then
        BASE_URL="https://github.com/Jomart02/ferro-ide/releases/latest/download"
    else
        BASE_URL="https://github.com/Jomart02/ferro-ide/releases/download/${VERSION}"
    fi
    echo "==> Downloading FerroIDE prebuilt binaries (${VERSION})..."
    curl -fsSL "${BASE_URL}/ferro-ide-linux-x86_64" -o "${INSTALL_BIN}/ferro-ide"
    curl -fsSL "${BASE_URL}/ferro-linux-x86_64" -o "${INSTALL_BIN}/ferro"
    chmod +x "${INSTALL_BIN}/ferro-ide" "${INSTALL_BIN}/ferro"
fi

cat > "${DESKTOP_DIR}/ferro-ide.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=FerroIDE
GenericName=Embedded Rust & C++ IDE
Comment=Fast native Rust & C++ IDE for Arduino, Raspberry Pi, ESP32, and STM32
Exec=${INSTALL_BIN}/ferro-ide
Terminal=false
Categories=Development;IDE;Electronics;
Keywords=rust;cpp;arduino;raspberrypi;pico;embedded;mcu;
StartupNotify=true
EOF

echo ""
echo "==> Installed:"
echo "    GUI : ${INSTALL_BIN}/ferro-ide"
echo "    CLI : ${INSTALL_BIN}/ferro"
echo "    App : ${DESKTOP_DIR}/ferro-ide.desktop"
echo ""
if [[ -f "${SCRIPT_DIR}/packaging/linux/99-ferro-ide.rules" ]]; then
    echo "==> Optional (non-root USB flashing on Linux):"
    echo "    sudo cp ${SCRIPT_DIR}/packaging/linux/99-ferro-ide.rules /etc/udev/rules.d/"
    echo "    sudo udevadm control --reload-rules && sudo udevadm trigger"
    echo "    sudo usermod -aG dialout,plugdev \"\$USER\"   # Arch: sudo usermod -aG uucp \"\$USER\""
else
    echo "==> Optional (non-root USB flashing on Linux):"
    echo "    curl -fsSL https://github.com/Jomart02/ferro-ide/releases/latest/download/99-ferro-ide.rules | sudo tee /etc/udev/rules.d/99-ferro-ide.rules >/dev/null"
    echo "    sudo udevadm control --reload-rules && sudo udevadm trigger"
    echo "    sudo usermod -aG dialout,plugdev \"\$USER\""
fi
