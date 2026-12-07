#!/usr/bin/env bash
# Inicia TeleNube (AppImage) en segundo plano, sin mostrar la ventana.
# La aplicación sigue corriendo y montando el disco; solo se oculta la ventana.
#
# Uso:
#   ./telenube-autostart.sh [/ruta/al/AppImage]
#
# Sin argumentos, usa el AppImage que esté junto a este script.
#
# Dependencias: wmctrl, xdotool (para ocultar la ventana)
#   Debian/Ubuntu: sudo apt install wmctrl xdotool
#   Fedora:        sudo dnf install wmctrl xdotool
#   Arch:          sudo pacman -S wmctrl xdotool

set -u

SCRIPT_DIR="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
APPIMAGE="${1:-$SCRIPT_DIR/TeleNube-0.1.0-x86_64.AppImage}"

if [ ! -f "$APPIMAGE" ]; then
    echo "No se encontró el AppImage: $APPIMAGE" >&2
    echo "Uso: $0 [ruta/al/AppImage]" >&2
    exit 1
fi

if [ ! -x "$APPIMAGE" ]; then
    echo "El AppImage no es ejecutable. Aplica: chmod +x \"$APPIMAGE\"" >&2
    exit 1
fi

for dep in wmctrl xdotool; do
    if ! command -v "$dep" >/dev/null 2>&1; then
        echo "Falta la dependencia '$dep'. Instálala con: sudo apt install wmctrl xdotool" >&2
        exit 1
    fi
done

# Lanzar la AppImage en segundo plano
"$APPIMAGE" &
APP_PID=$!

# Esperar a que aparezca la ventana (máximo ~15 s) y ocultarla
for _ in $(seq 1 30); do
    WIN_ID="$(wmctrl -lp | awk '/TeleNube/ && !/OpenCode/ {print $1; exit}')"
    if [ -n "${WIN_ID:-}" ]; then
        # unmap = oculta la ventana sin cerrar la aplicación
        xdotool windowunmap "$WIN_ID" 2>/dev/null || true
        break
    fi
    sleep 0.5
done

# El script termina; la app sigue corriendo en segundo plano
exit 0
