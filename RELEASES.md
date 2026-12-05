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

### 📥 Descarga
| Sistema | Formato |
|---------|---------|
| **AppImage** | `TeleNube-0.1.0-x86_64.AppImage` (5.1MB) |
| Flatpak | `telenube.flatpak` |
| Código fuente | `.tar.gz`, `.zip` |

### 🔧 Instalación

```bash
# 1. AppImage (más simple - arrastra y ejecuta)
wget https://github.com/dt-dragway/TeleDisco-/raw/main/TeleNube-0.1.0-x86_64.AppImage
chmod +x TeleNube-0.1.0-x86_64.AppImage
./TeleNube-0.1.0-x86_64.AppImage

# 2. Flatpak (recomendado para distribuciones soportadas)
flatpak install https://github.com/dt-dragway/TeleDisco-/raw/main/telenube.flatpak
flatpak run com.dt-dragway.TeleNube

# 3. Desde código fuente
tar -xzf TeleNube-0.1.0.tar.gz
cd TeleNube-0.1.0
cargo build --release
sudo cp target/release/telenube /usr/local/bin/
```

### 📋 Requisitos
- Linux con FUSE 3 (`sudo apt install fuse3` en Debian/Ubuntu)
- curl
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
| v1.0.0 | Futuro | Versión estable definitiva con todas las características