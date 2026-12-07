# Releases de TeleNube

## v0.1.0 (2026-12-04) - Primera versión estable

### ✅ Características incluidas
- Conexión con API de Telegram Bot (getMe, getChat, getFile, sendDocument)
- Detección automática de canal desde token del bot
- Montaje FUSE de archivos con límites de 16 MB
- Índice local de archivos con árbol de directorios
- Interfaz en español con 5 vistas: Inicio, Mi unidad, Conexión, Actividad, Ajustes
- Registro de actividad con timestamps
- Soporte Wayland y X11 (egui + glow)
- Wrapper de inicio en segundo plano (`telenube-autostart.sh`)

### 📥 Descarga

| Sistema | Formato |
|---------|---------|
| **Linux x86_64** | `TeleNube-0.1.0-x86_64.AppImage` (5.3 MB) |

> TeleNube se distribuye únicamente como **AppImage**. No se ofrecen paquetes Flatpak ni compilados de código fuente como método de instalación.

### 🔧 Instalación

```bash
# 1. Descargar el AppImage
wget https://github.com/dt-dragway/TeleDisco-/raw/main/TeleNube-0.1.0-x86_64.AppImage

# 2. Dar permisos de ejecución
chmod +x TeleNube-0.1.0-x86_64.AppImage

# 3. Ejecutar
./TeleNube-0.1.0-x86_64.AppImage
```

### 🔄 Inicio automático en segundo plano

```bash
# Dependencias del wrapper
sudo apt install wmctrl xdotool

# Descargar el wrapper y ejecutarlo
wget https://raw.githubusercontent.com/dt-dragway/TeleDisco-/main/telenube-autostart.sh
chmod +x telenube-autostart.sh
./telenube-autostart.sh
```

### 📋 Requisitos
- Linux con FUSE 3 (`sudo apt install fuse3` en Debian/Ubuntu)
- curl
- `wmctrl` y `xdotool` (solo para el inicio en segundo plano)
- Bot de Telegram y canal privado

### 📖 Documentación
- [README.md](README.md) - Guía completa de uso

---

## v0.0.1 (2026-12-03) - Prototipo inicial

**⚠️ NO RECOMENDADO PARA USO** — Versión de prueba

- Estructura básica del proyecto
- Compilación inicial exitosa
- Capturas de pantalla de todas las vistas

---

## Próximas versiones

| Versión | Estado | Descripción |
|---------|--------|-------------|
| v0.1.1 | En desarrollo | Correcciones menores y mejoras de estabilidad |
| v0.2.0 | Planeado | Nuevas funcionalidades y mejoras UI |
| v1.0.0 | Futuro | Versión estable definitiva con todas las características |
