# TeleNube — Tu disco en Telegram

Convierte el almacenamiento de un canal de Telegram en un disco montado en Linux, con una ventana sencilla en español.

![Interface principal](shots/home.png)

## 📦 Características

- **Almacenamiento en la nube**: Guarda tus archivos como documentos en tu canal privado de Telegram
- **FUSE integrado**: Aparece como una carpeta normal en el explorador de archivos
- **Interfaz en español**: Cinco vistas cuidadas (Inicio, Mi unidad, Conexión, Actividad, Ajustes)
- **Límite de archivos**: Manejo automático de partes de 16 MB (límite de la API de Telegram)
- **Índice local**: Lleva un registro de nombres, carpetas y tamaños

## 🚀 Primer Uso

### 1. Requisitos previos

```bash
# En Debian/Ubuntu:
sudo apt install fuse3 curl

# En Fedora:
sudo dnf install fuse3 curl

# En Arch Linux:
sudo pacman -S fuse2 curl
```

> **Nota:** El programa detecta automáticamente si FUSE o curl no están disponibles.

### 2. Obtener credenciales de Telegram

1. Abre Telegram y habla con **[@BotFather](https://t.me/BotFather)**
2. Ejecuta `/newbot` y sigue los pasos
3. Copia el **token** que te da BotFather

### 3. Crear canal privado

1. Abre Telegram → Menú → **Nueva publicación**
2. Configura el canal como **Privado**
3. Añade tu bot como **administrador** (es indispensable)

### 4. Configurar TeleNube

1. Ejecuta TeleNube
2. En la vista **Conexión**:
   - Pega el token del bot
   - Escribe el canal (`-100...` o `@tucanal`)
   - Pulsa **Probar y guardar**
3. En **Ajustes**, personaliza la ruta del disco (por defecto: `~/TelegramDisk`)
4. Pulsa **Montar unidad**

### 5. Usar tu disco

El disco aparecerá en la ruta configurada. ¡Como cualquier carpeta normal!

![Vista de unidad montada](shots/drive.png)

## 📦 Instalación

### Opción 1: Flatpak (Recomendado)

```bash
# Instalar dependencias
flatpak install flathub org.freedesktop.Platform
flatpak install flathub org.freedesktop.Sdk

# Instalar TeleNube desde el repositorio
flatpak install https://github.com/dt-dragway/TeleDisco-/raw/main/telenube.flatpak
```

### Opción 2: Desde código fuente

```bash
# Requisitos: Rust + cargo
git clone https://github.com/dt-dragway/TeleDisco-.git
cd TeleDisco-
cargo build --release
sudo cp target/release/telenube /usr/local/bin/
```

### Opción 3: AppImage (Próximamente)

```bash
# Descargar de releases
wget https://github.com/dt-dragway/TeleDisco-/releases/latest/download/telenube-x86_64.AppImage
chmod +x telenube-x86_64.AppImage
./telenube-x86_64.AppImage
```

## 🛠️ Compilación

### Requisitos

- Rust 1.70+ (usa `rustup` para gestionar versiones)
- Cargo

### Compilar

```bash
# Clonar el repositorio
git clone https://github.com/dt-dragway/TeleDisco-.git
cd TeleDisco-

# Compilar
cargo build --release

# Ejecutar
./target/release/telenube
```

### Opciones de ejecución

```bash
# Captura de pantalla de una vista específica
./target/release/telenube --screenshot output.png --view home
./target/release/telenube --screenshot output.png --view drive
./target/release/telenube --screenshot output.png --view connect
./target/release/telenube --screenshot output.png --view log
./target/release/telenube --screenshot output.png --view settings

# Modo worker para montaje FUSE
./target/release/telenube --mount-worker
```

## 📁 Estructura del Proyecto

```
TeleDisco-/
├── src/                    # Código fuente Rust
│   ├── main.rs             # Punto de entrada
│   ├── app.rs              # Lógica de la aplicación
│   ├── backend/            # Backend: Telegram, FUSE, índice
│   │   ├── config.rs
│   │   ├── index.rs
│   │   ├── mount.rs
│   │   ├── telegram.rs
│   │   ├── worker.rs
│   │   └── mod.rs
│   └── ui/                 # Interfaz de usuario (egui)
│       ├── mod.rs
│       └── theme.rs
├── assets/                 # Recursos (fuentes, iconos)
├── shots/                  # Capturas de pantalla para documentación
├── icons/                  # Iconos del proyecto
│   └── hicolor/scalable/apps/telenube.svg
├── metainfo/               # Metadatos para Flatpak/AppStream
├── applications/           # Archivos .desktop
├── Cargo.toml              # Dependencias del proyecto
├── README.md               # Este archivo
├── CHANGELOG.md            # Historial de cambios
├── LICENSE                 # Licencia MIT
└── telenube.flatpak        # Manifest para Flatpak
```

## ⚠️ Límites y Consideraciones

### Limitaciones de Telegram

- **No hay cuota fija** de almacenamiento — depende de tu canal
- **Tamaño máximo de archivo**: 50 MB subida / 20 MB descarga
- **Partes de 16 MB**: Los archivos se dividen automáticamente
- **Límite de mensajes**: Posible límite de mensajes en el canal (recomendado: usar canal con mucha capacidad)

### Seguridad

⚠️ **Nunca compartas tu token** de bot. Si lo pierdes, revoca y crea uno nuevo con BotFather.

### Almacenamiento

- Los archivos se guardan **en tu propio canal de Telegram** (tu copia de seguridad)
- TeleNube solo guarda una **configuración local** (`config.json`) y un **índice** (`index.json`)
- Para datos críticos, mantén una copia de seguridad adicional

## 🔧 Configuración Avanzada

### Montaje en discos externos o particiones separión (FUSE y `user_allow_other`)

Si quieres montar la unidad en una ruta fuera de tu carpeta personal (por ejemplo `/media/usuario/Gaming/SKDisk` o `/mnt/disco`), FUSE requiere el permiso `user_allow_other`. Sin él, el montaje falla con:

```
fusermount3: option allow_other only allowed if 'user_allow_other' is set in /etc/fuse.conf
```

**Solución:**
1. Edita el archivo de configuración:
   ```bash
   sudo nano /etc/fuse.conf
   ```
2. Descomenta (quita el `#`) la línea `user_allow_other`.
3. Guarda y cierra.
4. Reinicia tu sesión de usuario (cierra sesión y vuelve a entrar).

**Alternativa sin sudo:** usa una ruta dentro de tu carpeta personal, por ejemplo `~/TelegramDisk` o `~/Gaming/SKDisk`, que no requiere este permiso.

> TeleNube detecta automáticamente si la ruta requiere `allow_other` y, si no está habilitado, muestra un mensaje con las opciones disponibles en lugar de un error críptico.

### Variables de entorno

```bash
# Directorio de montaje alternativo
TELENUBO_MOUNT_DIR=/ruta/personal

# Límite de espacio de visualización (GB)
TELENUBO_DISPLAY_LIMIT=512
```

### Archivo de configuración

La configuración se guarda en `${XDG_CONFIG_HOME}/telenube/config.json` (normalmente `~/.config/telenube/config.json`):

```json
{
  "bot_token": "123456789:ABCDEF...",
  "chat_id": "-1001234567890",
  "chat_title": "Mi Canal",
  "bot_name": "MiBot",
  "mount_dir": "TelegramDisk",
  "display_limit_gb": 1024,
  "autostart": false
}
```

## 📊 API de Telegram

TeleNube utiliza las siguientes APIs de Telegram Bot:

- `getMe` - Verificar credenciales del bot
- `getChat` - Obtener información del canal
- `getFile` - Descargar archivos (en partes de 16 MB)
- `sendDocument` - Subir archivos al canal

Límites oficiales de la API: https://core.telegram.org/bots/api#using-the-api

## 🤝 Contribuir

¡Las contribuciones son bienvenidas! Para contribuir:

1. Fork del repositorio
2. Crear una rama con características (`git checkout -b feature/nueva-funcionalidad`)
3. Commit de cambios (`git commit -am 'Añadir nueva funcionalidad'`)
4. Push a la rama (`git push origin feature/nueva-funcionalidad`)
5. Abrir Pull Request

## 📱 Créditos

- **[@BotFather](https://t.me/BotFather)** — Creación de bots
- **[Telegram Bot API](https://core.telegram.org/bots/api)** — Documentación oficial
- **[eGUI/eframe](https://github.com/emilk/egui)** — Framework de UI
- **Autor:** dt-dragway — Creación del proyecto y desarrollo

## 🤝 Agradecimientos

Agradezco a la comunidad de desarrolladores Rust y a los creadores de egui por sus herramientas increíbles que permiten construir aplicaciones de escritorio modernas.

## 📄 Licencia

MIT License - Ver archivo `LICENSE` para más detalles.

---

**¡Listo!** Ahora tienes tu propio disco en la nube usando Telegram.