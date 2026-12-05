use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::config::Config;

pub fn find_fusermount() -> Option<PathBuf> {
    for name in ["fusermount3", "fusermount"] {
        if let Ok(path) = which(name) {
            return Some(path);
        }
    }
    // Common locations even when PATH is unusual.
    for path in ["/usr/bin/fusermount3", "/bin/fusermount3", "/usr/bin/fusermount", "/bin/fusermount"] {
        let p = PathBuf::from(path);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn which(name: &str) -> Result<PathBuf, ()> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(())
}

pub fn fuse_available() -> bool {
    Path::new("/dev/fuse").exists() && find_fusermount().is_some()
}

pub fn fuse_note() -> String {
    if !Path::new("/dev/fuse").exists() {
        return "Este equipo no expone /dev/fuse. En Debian/Ubuntu instala con «sudo apt install fuse3» y vuelve a iniciar sesión.".to_string();
    }
    if find_fusermount().is_none() {
        return "Falta el comando fusermount3. Instala el paquete fuse3 de tu distribución (en Debian/Ubuntu: «sudo apt install fuse3»).".to_string();
    }
    "FUSE listo para montar.".to_string()
}

pub fn allow_other_enabled() -> bool {
    // Verificar si user_allow_other está en /etc/fuse.conf
    if let Ok(content) = std::fs::read_to_string("/etc/fuse.conf") {
        return content.lines().any(|line| line == "user_allow_other" || line.starts_with("user_allow_other"));
    }
    false
}

pub fn is_mounted(mount_dir: &Path) -> bool {
    let target = mount_dir.to_string_lossy().to_string();
    match std::fs::read_to_string("/proc/self/mountinfo") {
        Ok(text) => text.lines().any(|line| {
            let mut parts = line.split_whitespace();
            let _id = parts.next();
            let _parent = parts.next();
            let _major = parts.next();
            let _minor = parts.next();
            let root = parts.next();
            let point = parts.next();
            let _opts = parts.next();
            let Some(point) = point else { return false };
            let unescaped = unescape_mount(point);
            unescaped == target
                || (root == Some("/") && unescaped.ends_with("/TelegramDisk") && target.ends_with("/TelegramDisk"))
        }),
        Err(_) => false,
    }
}

fn unescape_mount(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            if let Ok(code) = u8::from_str_radix(&text[i + 1..i + 4], 8) {
                out.push(code as char);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

pub fn log_path() -> PathBuf {
    Config::data_dir().join("mount.log")
}

pub fn tail_log(lines: usize) -> String {
    match std::fs::read_to_string(log_path()) {
        Ok(text) => {
            let all: Vec<&str> = text.lines().collect();
            let start = all.len().saturating_sub(lines);
            all[start..].join("\n")
        }
        Err(_) => String::new(),
    }
}

pub fn append_log(message: &str) {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{message}");
    }
}

pub fn start_mount(cfg: &Config) -> Result<String, String> {
    if !cfg.is_connected() {
        return Err("Primero conecta tu bot y tu canal de Telegram.".to_string());
    }
    let mount_dir = cfg.mount_dir_path();
    if is_mounted(&mount_dir) {
        return Ok("La unidad ya estaba montada.".to_string());
    }
    if !fuse_available() {
        return Err(fuse_note());
    }
    
    // Verificar si la ruta requiere allow_other y si está disponible
    let needs_allow_other = mount_dir.to_string_lossy().contains("/media/") ||
                           mount_dir.to_string_lossy().starts_with("/mnt/") ||
                           mount_dir.to_string_lossy().contains("/run/media/");
    
    if needs_allow_other && !allow_other_enabled() {
        let home = dirs::home_dir()
            .map(|p| p.join("TelegramDisk"))
            .unwrap_or_else(|| PathBuf::from("TelegramDisk"));
        return Err(format!(
            "La ruta '{}' requiere permiso 'user_allow_other' en /etc/fuse.conf.\n\n\
            Soluciones:\n\
            1. Edita /etc/fuse.conf y agrega 'user_allow_other' (requiere sudo)\n\
            2. Usa una ruta en tu home: '{}'\n\
            3. En Ajustes, cambia la ruta del disco",
            mount_dir.display(),
            home.display()
        ));
    }
    
    std::fs::create_dir_all(&mount_dir)
        .map_err(|e| format!("No pude crear la carpeta de montaje: {e}"))?;
    let exe = std::env::current_exe().map_err(|e| format!("No encuentro el programa: {e}"))?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
        .map_err(|e| format!("No pude abrir el registro: {e}"))?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    let child = Command::new(exe)
        .arg("--mount-worker")
        .env("RUST_BACKTRACE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()
        .map_err(|e| format!("No pude iniciar el montaje: {e}"))?;
    // Detach: the worker keeps running even if the UI closes.
    let _ = child.id();
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if is_mounted(&mount_dir) {
            return Ok(format!("Unidad montada en {}.", mount_dir.display()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let tail = tail_log(8);
    if tail.is_empty() {
        Err("El montaje no terminó de arrancar. Revisa que /dev/fuse esté disponible.".to_string())
    } else {
        Err(format!("El montaje no arrancó.\n{tail}"))
    }
}

pub fn stop_mount(mount_dir: &Path) -> Result<String, String> {
    if !is_mounted(mount_dir) {
        return Ok("La unidad no estaba montada.".to_string());
    }
    let mut errors = Vec::new();
    if let Some(fusermount) = find_fusermount() {
        for args in [vec!["-u", "-z"], vec!["-u"]] {
            let mut cmd = Command::new(&fusermount);
            for a in &args {
                cmd.arg(a);
            }
            cmd.arg(mount_dir);
            match cmd.output() {
                Ok(out) if out.status.success() => {
                    if !is_mounted(mount_dir) {
                        return Ok("Unidad desmontada.".to_string());
                    }
                }
                Ok(out) => errors.push(String::from_utf8_lossy(&out.stderr).trim().to_string()),
                Err(e) => errors.push(e.to_string()),
            }
        }
    }
    let status = Command::new("umount").arg(mount_dir).output();
    match status {
        Ok(out) if out.status.success() && !is_mounted(mount_dir) => {
            Ok("Unidad desmontada.".to_string())
        }
        _ => {
            if is_mounted(mount_dir) {
                Err(format!(
                    "No pude desmontar la unidad. {}",
                    errors.into_iter().find(|e| !e.is_empty()).unwrap_or_default()
                ))
            } else {
                Ok("Unidad desmontada.".to_string())
            }
        }
    }
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("La carpeta todavía no existe. Monta la unidad primero.".to_string());
    }
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("No pude abrir el explorador: {e}"))
}

fn autostart_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("telenube.desktop")
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = autostart_path();
    if !enabled {
        match std::fs::remove_file(&path) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("No pude quitar el inicio automático: {e}")),
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let contents = format!(
        "[Desktop Entry]\nType=Application\nName=TeleNube\nComment=Monta tu disco de Telegram al iniciar sesión\nExec=\"{}\" --mount-worker\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.to_string_lossy()
    );
    std::fs::write(&path, contents).map_err(|e| format!("No pude escribir el inicio automático: {e}"))
}

#[allow(dead_code)]
pub fn quota_estimate(used: u64, limit_gb: u64) -> (u64, u64) {
    let total = used.saturating_add(limit_gb.saturating_mul(1024 * 1024 * 1024));
    (total, limit_gb.saturating_mul(1024 * 1024 * 1024))
}
