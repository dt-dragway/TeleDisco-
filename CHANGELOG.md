# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Cambiado
- Distribución oficial unificada como **AppImage**. Se retiran Flatpak y la compilación desde código fuente como métodos de instalación.
- README y RELEASES reescritos para el flujo AppImage-only.

### Agregado
- `telenube-autostart.sh`: wrapper para iniciar TeleNube en segundo plano (sin ventana visible) al iniciar sesión.

### Eliminado
- Artefacto `telenube.flatpak` del repositorio.
- Sección de instalación vía Flatpak.

## [0.1.0] - 2026-12-04

### Agregado
- ✅ Conexión con API de Telegram Bot (getMe, getChat, getFile, sendDocument)
- ✅ Detección automática de canal desde token del bot
- ✅ Montaje FUSE de archivos con límites de 16 MB
- ✅ Índice local de archivos con árbol de directorios
- ✅ Interfaz en español con 5 vistas: Inicio, Mi unidad, Conexión, Actividad, Ajustes
- ✅ Registro de actividad con timestamps
- ✅ Modo screenshot para pruebas automatizadas
- ✅ Soporte Wayland y X11 (egui + glow)
- ✅ Fuentes Roboto integradas sin dependencias externas
- ✅ Guardado automático de configuración

### Características técnicas
- Almacenamiento de archivos en partes de 16 MB (límite API Telegram)
- Navegador de archivos con vista previa de tamaño y fecha
- Detección automática de FUSE disponible
- Worker de montaje independiente para no bloquear la UI

### Conocidos
- ⚠️ Necesita `/dev/fuse` y `fuse3` para montaje real
- ⚠️ Requiere token de bot y canal privado configurado previamente
- ⚠️ Sin pruebas de montaje reales en entorno de desarrollo

## [0.0.1] - 2026-12-03

### Inicial
- Prototipo de compilación exitosa
- Estructura básica del proyecto
- Capturas de pantalla de todas las vistas

---

## [Unreleased]

### Planificado
- [ ] Modo oscuro personalizable
- [ ] Soporte para múltiples canales
- [ ] Compresión automática de archivos antiguos
- [ ] Notificaciones de actividad
- [ ] Sincronización bidireccional