use serde_json::Value;
use std::path::Path;
use std::process::Command;

pub fn curl_available() -> bool {
    Command::new("curl")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn sanitize(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_string()
    } else {
        text.replace(token, "***")
    }
}

fn run_curl(args: &[String], token: &str) -> Result<String, String> {
    let out = Command::new("curl")
        .args(args)
        .output()
        .map_err(|e| sanitize(&format!("No pude ejecutar curl: {e}"), token))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() && stdout.trim().is_empty() {
        let msg = if stderr.trim().is_empty() {
            format!("curl terminó con error ({})", out.status)
        } else {
            stderr.trim().to_string()
        };
        return Err(sanitize(&msg, token));
    }
    Ok(stdout)
}

pub fn api(token: &str, method: &str, fields: &[(&str, &str)]) -> Result<Value, String> {
    if token.trim().is_empty() {
        return Err("Falta el token del bot.".to_string());
    }
    let url = format!("https://api.telegram.org/bot{}/{}", token.trim(), method);
    let mut args = vec![
        "-sS".to_string(),
        "--connect-timeout".to_string(),
        "12".to_string(),
        "--max-time".to_string(),
        "45".to_string(),
        "-X".to_string(),
        "POST".to_string(),
    ];
    for (k, v) in fields {
        args.push("--data-urlencode".to_string());
        args.push(format!("{k}={v}"));
    }
    args.push(url);
    let body = run_curl(&args, token)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| sanitize("Telegram respondió algo que no se pudo leer.", token))?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(value.get("result").cloned().unwrap_or(Value::Null))
    } else {
        let desc = value
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("Telegram rechazó la petición.");
        Err(sanitize(desc, token))
    }
}

pub struct ConnectionInfo {
    pub bot_name: String,
    pub chat_title: String,
    pub chat_id: String,
}

pub fn test_connection(token: &str, chat_id: &str) -> Result<ConnectionInfo, String> {
    let me = api(token, "getMe", &[])?;
    let bot_name = me
        .get("username")
        .and_then(Value::as_str)
        .map(|u| format!("@{u}"))
        .or_else(|| me.get("first_name").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "Bot".to_string());
    let chat = api(token, "getChat", &[("chat_id", chat_id.trim())])?;
    let title = chat
        .get("title")
        .and_then(Value::as_str)
        .or_else(|| chat.get("username").and_then(Value::as_str))
        .unwrap_or("Canal de Telegram")
        .to_string();
    let resolved_id = chat
        .get("id")
        .map(value_to_id)
        .unwrap_or_else(|| chat_id.trim().to_string());
    Ok(ConnectionInfo {
        bot_name,
        chat_title: title,
        chat_id: resolved_id,
    })
}

fn value_to_id(value: &Value) -> String {
    if let Some(s) = value.as_str() {
        s.to_string()
    } else if let Some(i) = value.as_i64() {
        i.to_string()
    } else if let Some(u) = value.as_u64() {
        u.to_string()
    } else {
        String::new()
    }
}

/// Looks at recent bot updates for the channel where the bot was added.
pub fn detect_channel(token: &str) -> Result<ConnectionInfo, String> {
    let updates = api(token, "getUpdates", &[("limit", "100"), ("timeout", "0")])?;
    let me = api(token, "getMe", &[])?;
    let bot_name = me
        .get("username")
        .and_then(Value::as_str)
        .map(|u| format!("@{u}"))
        .unwrap_or_else(|| "Bot".to_string());
    let list = updates.as_array().cloned().unwrap_or_default();
    for update in list.iter().rev() {
        let candidates = ["channel_post", "my_chat_member", "message", "edited_channel_post"];
        for key in candidates {
            if let Some(obj) = update.get(key) {
                let chat = obj.get("chat").or_else(|| obj.get("chat"));
                let Some(chat) = chat else { continue };
                let kind = chat.get("type").and_then(Value::as_str).unwrap_or("");
                if kind == "channel" || kind == "supergroup" || kind == "group" {
                    let id = chat.get("id").map(value_to_id).unwrap_or_default();
                    let title = chat
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Canal de Telegram")
                        .to_string();
                    if !id.is_empty() {
                        return Ok(ConnectionInfo {
                            bot_name,
                            chat_title: title,
                            chat_id: id,
                        });
                    }
                }
            }
        }
    }
    Err("Aún no veo el canal. Abre tu canal, añade el bot como administrador y publica cualquier mensaje; después pulsa Detectar otra vez.".to_string())
}

pub fn send_document(
    token: &str,
    chat_id: &str,
    file: &Path,
    caption: &str,
) -> Result<(String, i64), String> {
    let url = format!("https://api.telegram.org/bot{}/sendDocument", token.trim());
    let mut args = vec![
        "-sS".to_string(),
        "--connect-timeout".to_string(),
        "15".to_string(),
        "--max-time".to_string(),
        "600".to_string(),
        "-F".to_string(),
        format!("chat_id={}", chat_id.trim()),
        "-F".to_string(),
        format!("document=@{}", file.to_string_lossy()),
        "-F".to_string(),
        format!("caption={caption}"),
    ];
    args.push(url);
    let body = run_curl(&args, token)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| sanitize("Telegram no devolvió una respuesta válida al subir.", token))?;
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        let desc = value
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("No se pudo subir el archivo.");
        return Err(sanitize(desc, token));
    }
    let result = value.get("result").cloned().unwrap_or(Value::Null);
    let message_id = result.get("message_id").and_then(Value::as_i64).unwrap_or(0);
    let file_id = result
        .get("document")
        .and_then(|d| d.get("file_id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if file_id.is_empty() {
        return Err("Telegram subió el archivo pero no devolvió su identificador.".to_string());
    }
    Ok((file_id, message_id))
}

pub fn download_file(token: &str, file_id: &str, dest: &Path) -> Result<u64, String> {
    let info = api(token, "getFile", &[("file_id", file_id)])?;
    let file_path = info
        .get("file_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "Telegram no devolvió la ruta del archivo.".to_string())?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let url = format!(
        "https://api.telegram.org/file/bot{}/{}",
        token.trim(),
        file_path
    );
    let out = Command::new("curl")
        .args([
            "-sS".to_string(),
            "--fail".to_string(),
            "--connect-timeout".to_string(),
            "15".to_string(),
            "--max-time".to_string(),
            "600".to_string(),
            "-o".to_string(),
            dest.to_string_lossy().to_string(),
            url,
        ])
        .output()
        .map_err(|e| sanitize(&format!("No pude descargar el archivo: {e}"), token))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        return Err(sanitize(
            if err.trim().is_empty() {
                "La descarga desde Telegram falló."
            } else {
                err.trim()
            },
            token,
        ));
    }
    Ok(std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0))
}

pub fn delete_message(token: &str, chat_id: &str, message_id: i64) {
    if message_id == 0 {
        return;
    }
    let _ = api(
        token,
        "deleteMessage",
        &[("chat_id", chat_id), ("message_id", &message_id.to_string())],
    );
}
