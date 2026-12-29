#!/usr/bin/env bash
set -euo pipefail

# FerroIDE Linux Installer
# Builds release binaries, installs to ~/.local/bin, and creates a desktop application entry.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_BIN="${HOME}/.local/bin"
DESKTOP_DIR="${HOME}/.local/share/applications"

echo "==> Building FerroIDE (release)..."
cd "${REPO_ROOT}"
cargo build --release --workspace

mkdir -p "${INSTALL_BIN}" "${DESKTOP_DIR}"
install -m 755 "${REPO_ROOT}/target/release/ferro-ide" "${INSTALL_BIN}/ferro-ide"
install -m 755 "${REPO_ROOT}/target/release/ferro" "${INSTALL_BIN}/ferro"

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
echo "==> Optional (recommended for USB flashing without sudo):"
echo "    sudo cp ${REPO_ROOT}/packaging/linux/99-ferro-ide.rules /etc/udev/rules.d/"
echo "    sudo udevadm control --reload-rules && sudo udevadm trigger"
echo "    sudo usermod -aG dialout,plugdev \"\$USER\"   # (or 'uucp' on Arch Linux)"
echo "    (Then log out and back in.)"
