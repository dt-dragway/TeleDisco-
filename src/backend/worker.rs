//! Headless mount worker: exposes the Telegram-backed index as a real FUSE
//! filesystem. The GUI starts this process with `--mount-worker` so the drive
//! keeps working even if the window is closed.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fuser::{
    FileAttr, FileType, Filesystem, MountOption, ReplyAttr, ReplyCreate, ReplyData,
    ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyStatfs, ReplyWrite,
};

use super::config::Config;
use super::index::{join, now_secs, parent_of, Chunk, Entry, Index};
use super::telegram;
use super::mount;

const TTL: Duration = Duration::from_secs(1);

struct FileBuffer {
    data: Vec<u8>,
    dirty: bool,
}

struct TeleNubeFs {
    cfg: Config,
    index: Index,
    by_path: HashMap<String, u64>,
    by_ino: HashMap<u64, String>,
    next_ino: u64,
    buffers: HashMap<u64, FileBuffer>,
    chunk_bytes: u64,
}

fn unix(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs.max(0) as u64)
}

fn safe_name(file_id: &str) -> String {
    let cleaned: String = file_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(120)
        .collect();
    if cleaned.is_empty() {
        format!("chunk-{}", now_secs())
    } else {
        cleaned
    }
}

impl TeleNubeFs {
    fn new(cfg: Config) -> Self {
        let mut index = Index::load();
        index.ensure_root();
        let mut fs = Self {
            cfg,
            index,
            by_path: HashMap::new(),
            by_ino: HashMap::new(),
            next_ino: 1,
            buffers: HashMap::new(),
            chunk_bytes: 16 * 1024 * 1024,
        };
        fs.chunk_bytes = fs.cfg.chunk_mb.clamp(1, 20) * 1024 * 1024;
        fs.register("/");
        let mut paths: Vec<String> = fs.index.entries.keys().cloned().collect();
        paths.sort();
        for path in paths {
            fs.register(&path);
        }
        fs
    }

    fn register(&mut self, path: &str) -> u64 {
        if let Some(ino) = self.by_path.get(path) {
            return *ino;
        }
        let ino = self.next_ino;
        self.next_ino += 1;
        self.by_path.insert(path.to_string(), ino);
        self.by_ino.insert(ino, path.to_string());
        ino
    }

    fn path_of(&self, ino: u64) -> Option<String> {
        self.by_ino.get(&ino).cloned()
    }

    fn entry(&self, ino: u64) -> Option<&Entry> {
        let path = self.by_ino.get(&ino)?;
        self.index.entries.get(path)
    }

    fn attr(&self, ino: u64) -> Option<FileAttr> {
        let entry = self.entry(ino)?;
        let kind = if entry.is_dir {
            FileType::Directory
        } else {
            FileType::RegularFile
        };
        let mtime = unix(entry.mtime);
        Some(FileAttr {
            ino,
            size: if entry.is_dir { 0 } else { entry.size },
            blocks: (entry.size + 511) / 512,
            atime: mtime,
            mtime,
            ctime: mtime,
            crtime: mtime,
            kind,
            perm: if entry.is_dir { 0o755 } else { 0o644 },
            nlink: if entry.is_dir { 2 } else { 1 },
            uid: unsafe { libc::geteuid() },
            gid: unsafe { libc::getegid() },
            rdev: 0,
            flags: 0,
            blksize: 4096,
        })
    }

    fn save_index(&mut self) {
        if let Err(e) = self.index.save() {
            mount::append_log(&format!("No pude guardar el índice: {e}"));
        }
    }

    fn cache_path(&self, file_id: &str) -> PathBuf {
        Config::cache_dir().join("chunks").join(safe_name(file_id))
    }

    fn load_chunk(&self, chunk: &Chunk) -> Result<PathBuf, i32> {
        let path = self.cache_path(&chunk.file_id);
        if path.exists() {
            return Ok(path);
        }
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return Err(libc::EIO);
            }
        }
        telegram::download_file(&self.cfg.bot_token, &chunk.file_id, &path)
            .map_err(|e| {
                mount::append_log(&format!("Error descargando una parte: {e}"));
                libc::EIO
            })?;
        Ok(path)
    }

    fn read_all(&self, ino: u64) -> Result<Vec<u8>, i32> {
        if let Some(buffer) = self.buffers.get(&ino) {
            return Ok(buffer.data.clone());
        }
        let entry = self.entry(ino).ok_or(libc::ENOENT)?.clone();
        let mut out = Vec::with_capacity(entry.size as usize);
        for chunk in &entry.chunks {
            let path = self.load_chunk(chunk)?;
            let data = std::fs::read(&path).map_err(|_| libc::EIO)?;
            out.extend_from_slice(&data[..data.len().min(chunk.size as usize)]);
        }
        out.truncate(entry.size as usize);
        Ok(out)
    }

    fn read_range(&self, ino: u64, offset: i64, size: u32) -> Result<Vec<u8>, i32> {
        let offset = offset.max(0) as u64;
        let want = size as u64;
        if let Some(buffer) = self.buffers.get(&ino) {
            return Ok(slice_buffer(&buffer.data, offset, want));
        }
        let entry = self.entry(ino).ok_or(libc::ENOENT)?.clone();
        if entry.is_dir {
            return Err(libc::EISDIR);
        }
        if offset >= entry.size {
            return Ok(Vec::new());
        }
        let end = (offset + want).min(entry.size);
        let mut out = Vec::with_capacity((end - offset) as usize);
        let mut base: u64 = 0;
        for chunk in &entry.chunks {
            let chunk_end = base + chunk.size;
            if chunk_end > offset && base < end {
                let path = self.load_chunk(chunk)?;
                let data = std::fs::read(&path).map_err(|_| libc::EIO)?;
                let take_len = data.len().min(chunk.size as usize);
                let data = &data[..take_len];
                let local_start = offset.saturating_sub(base) as usize;
                let local_end = (end - base) as usize;
                if local_start < data.len() {
                    let stop = local_end.min(data.len());
                    out.extend_from_slice(&data[local_start..stop]);
                } else {
                    let missing = local_end.saturating_sub(data.len());
                    out.extend(std::iter::repeat(0).take(missing));
                }
            }
            base = chunk_end;
            if base >= end {
                break;
            }
        }
        let expected = (end - offset) as usize;
        if out.len() < expected {
            out.resize(expected, 0);
        }
        out.truncate(expected);
        Ok(out)
    }

    fn upload(&mut self, ino: u64) -> Result<(), i32> {
        let Some(buffer) = self.buffers.get(&ino) else {
            return Ok(());
        };
        if !buffer.dirty {
            return Ok(());
        }
        let path = self.path_of(ino).ok_or(libc::ENOENT)?;
        let data = buffer.data.clone();
        let old = self.index.entries.get(&path).cloned();
        let mut chunks: Vec<Chunk> = Vec::new();
        let total_parts = if data.is_empty() {
            1
        } else {
            (data.len() + self.chunk_bytes as usize - 1) / self.chunk_bytes as usize
        };
        for index in 0..total_parts {
            let end = ((index + 1) * self.chunk_bytes as usize).min(data.len());
            let start = (index * self.chunk_bytes as usize).min(end);
            let slice = &data[start..end];
            let temp = Config::cache_dir()
                .join("upload")
                .join(format!("{}-{}-{}", now_secs(), std::process::id(), index));
            if let Some(parent) = temp.parent() {
                std::fs::create_dir_all(parent).map_err(|_| libc::EIO)?;
            }
            std::fs::write(&temp, slice).map_err(|_| libc::EIO)?;
            let caption = format!(
                "TeleNube · {} · parte {}/{}",
                path.trim_start_matches('/'),
                index + 1,
                total_parts
            );
            let sent = telegram::send_document(
                &self.cfg.bot_token,
                &self.cfg.chat_id,
                &temp,
                &caption,
            );
            let _ = std::fs::remove_file(&temp);
            match sent {
                Ok((file_id, message_id)) => chunks.push(Chunk {
                    file_id,
                    message_id,
                    size: (end - start) as u64,
                }),
                Err(e) => {
                    mount::append_log(&format!("No pude subir {path}: {e}"));
                    return Err(libc::EIO);
                }
            }
            if end >= data.len() {
                break;
            }
        }
        if let Some(old) = old {
            if let Some(entry) = self.index.entries.get(&path) {
                for chunk in &entry.chunks {
                    telegram::delete_message(&self.cfg.bot_token, &self.cfg.chat_id, chunk.message_id);
                }
            }
            let _ = old;
        }
        if let Some(entry) = self.index.entries.get_mut(&path) {
            entry.chunks = chunks;
            entry.size = data.len() as u64;
            entry.mtime = now_secs();
            entry.is_dir = false;
        }
        self.buffers.remove(&ino);
        self.save_index();
        Ok(())
    }

    fn buffer_for_write(&mut self, ino: u64) -> Result<&mut FileBuffer, i32> {
        if !self.buffers.contains_key(&ino) {
            let data = self.read_all(ino)?;
            self.buffers.insert(
                ino,
                FileBuffer {
                    data,
                    dirty: false,
                },
            );
        }
        self.buffers.get_mut(&ino).ok_or(libc::EIO)
    }

    fn delete_entry_messages(&self, entry: &Entry) {
        for chunk in &entry.chunks {
            telegram::delete_message(&self.cfg.bot_token, &self.cfg.chat_id, chunk.message_id);
        }
    }
}

fn slice_buffer(data: &[u8], offset: u64, want: u64) -> Vec<u8> {
    if offset >= data.len() as u64 {
        return Vec::new();
    }
    let start = offset as usize;
    let end = (start + want as usize).min(data.len());
    data[start..end].to_vec()
}

impl Filesystem for TeleNubeFs {
    fn lookup(&mut self, _req: &fuser::Request<'_>, parent: u64, name: &OsStr, reply: ReplyEntry) {
        let Some(parent_path) = self.path_of(parent) else {
            return reply.error(libc::ENOENT);
        };
        let name = name.to_string_lossy();
        let path = join(&parent_path, &name);
        if !self.index.exists(&path) {
            return reply.error(libc::ENOENT);
        }
        let ino = self.register(&path);
        match self.attr(ino) {
            Some(attr) => reply.entry(&TTL, &attr, 0),
            None => reply.error(libc::ENOENT),
        }
    }

    fn getattr(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: Option<u64>,
        reply: ReplyAttr,
    ) {
        match self.attr(ino) {
            Some(attr) => reply.attr(&TTL, &attr),
            None => reply.error(libc::ENOENT),
        }
    }

    fn setattr(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _mode: Option<u32>,
        _uid: Option<u32>,
        _gid: Option<u32>,
        size: Option<u64>,
        _atime: Option<fuser::TimeOrNow>,
        mtime: Option<fuser::TimeOrNow>,
        _ctime: Option<SystemTime>,
        _fh: Option<u64>,
        _crtime: Option<SystemTime>,
        _chgtime: Option<SystemTime>,
        _bkuptime: Option<SystemTime>,
        _flags: Option<u32>,
        reply: ReplyAttr,
    ) {
        let Some(path) = self.path_of(ino) else {
            return reply.error(libc::ENOENT);
        };
        if let Some(size) = size {
            match self.buffer_for_write(ino) {
                Ok(buffer) => {
                    buffer.data.resize(size as usize, 0);
                    buffer.dirty = true;
                }
                Err(e) => return reply.error(e),
            }
        }
        if let Some(fuser::TimeOrNow::SpecificTime(t)) = mtime {
            let secs = t
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or_else(|_| now_secs());
            if let Some(entry) = self.index.entries.get_mut(&path) {
                entry.mtime = secs;
            }
        }
        if size.is_some() || mtime.is_some() {
            self.save_index();
        }
        match self.attr(ino) {
            Some(attr) => reply.attr(&TTL, &attr),
            None => reply.error(libc::ENOENT),
        }
    }

    fn mkdir(
        &mut self,
        _req: &fuser::Request<'_>,
        parent: u64,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        reply: ReplyEntry,
    ) {
        let Some(parent_path) = self.path_of(parent) else {
            return reply.error(libc::ENOENT);
        };
        let path = join(&parent_path, &name.to_string_lossy());
        if self.index.exists(&path) {
            return reply.error(libc::EEXIST);
        }
        let entry = Entry {
            path: path.clone(),
            is_dir: true,
            size: 0,
            mtime: now_secs(),
            chunks: vec![],
        };
        self.index.entries.insert(path.clone(), entry);
        let ino = self.register(&path);
        self.save_index();
        match self.attr(ino) {
            Some(attr) => reply.entry(&TTL, &attr, 0),
            None => reply.error(libc::EIO),
        }
    }

    fn create(
        &mut self,
        _req: &fuser::Request<'_>,
        parent: u64,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        _flags: i32,
        reply: ReplyCreate,
    ) {
        let Some(parent_path) = self.path_of(parent) else {
            return reply.error(libc::ENOENT);
        };
        let path = join(&parent_path, &name.to_string_lossy());
        if self.index.exists(&path) {
            return reply.error(libc::EEXIST);
        }
        let entry = Entry {
            path: path.clone(),
            is_dir: false,
            size: 0,
            mtime: now_secs(),
            chunks: vec![],
        };
        self.index.entries.insert(path.clone(), entry);
        let ino = self.register(&path);
        self.buffers.insert(
            ino,
            FileBuffer {
                data: Vec::new(),
                dirty: false,
            },
        );
        self.save_index();
        match self.attr(ino) {
            Some(attr) => reply.created(&TTL, &attr, 0, ino, 0),
            None => reply.error(libc::EIO),
        }
    }

    fn unlink(&mut self, _req: &fuser::Request<'_>, parent: u64, name: &OsStr, reply: ReplyEmpty) {
        let Some(parent_path) = self.path_of(parent) else {
            return reply.error(libc::ENOENT);
        };
        let path = join(&parent_path, &name.to_string_lossy());
        let Some(entry) = self.index.entries.get(&path).cloned() else {
            return reply.error(libc::ENOENT);
        };
        if entry.is_dir {
            return reply.error(libc::EISDIR);
        }
        self.delete_entry_messages(&entry);
        self.index.entries.remove(&path);
        if let Some(ino) = self.by_path.remove(&path) {
            self.by_ino.remove(&ino);
            self.buffers.remove(&ino);
        }
        self.save_index();
        reply.ok();
    }

    fn rmdir(&mut self, _req: &fuser::Request<'_>, parent: u64, name: &OsStr, reply: ReplyEmpty) {
        let Some(parent_path) = self.path_of(parent) else {
            return reply.error(libc::ENOENT);
        };
        let path = join(&parent_path, &name.to_string_lossy());
        let Some(entry) = self.index.entries.get(&path) else {
            return reply.error(libc::ENOENT);
        };
        if !entry.is_dir {
            return reply.error(libc::ENOTDIR);
        }
        if !self.index.children(&path).is_empty() {
            return reply.error(libc::ENOTEMPTY);
        }
        self.index.entries.remove(&path);
        if let Some(ino) = self.by_path.remove(&path) {
            self.by_ino.remove(&ino);
        }
        self.save_index();
        reply.ok();
    }

    fn rename(
        &mut self,
        _req: &fuser::Request<'_>,
        parent: u64,
        name: &OsStr,
        newparent: u64,
        newname: &OsStr,
        _flags: u32,
        reply: ReplyEmpty,
    ) {
        let (Some(parent_path), Some(new_parent_path)) =
            (self.path_of(parent), self.path_of(newparent))
        else {
            return reply.error(libc::ENOENT);
        };
        let old_path = join(&parent_path, &name.to_string_lossy());
        let new_path = join(&new_parent_path, &newname.to_string_lossy());
        if old_path == new_path {
            return reply.ok();
        }
        let Some(old_entry) = self.index.entries.get(&old_path).cloned() else {
            return reply.error(libc::ENOENT);
        };
        if let Some(target) = self.index.entries.get(&new_path) {
            if target.is_dir || old_entry.is_dir {
                return reply.error(libc::EISDIR);
            }
        }
        if old_entry.is_dir && new_path.starts_with(&format!("{old_path}/")) {
            return reply.error(libc::EINVAL);
        }
        let mut moved: Vec<(String, Entry)> = Vec::new();
        let prefix = format!("{old_path}/");
        let keys: Vec<String> = self.index.entries.keys().cloned().collect();
        for key in keys {
            if key == old_path || key.starts_with(&prefix) {
                if let Some(mut entry) = self.index.entries.remove(&key) {
                    let suffix = key.strip_prefix(&old_path).unwrap_or("");
                    let next_path = format!("{new_path}{suffix}");
                    entry.path = next_path.clone();
                    moved.push((next_path, entry));
                }
            }
        }
        for (path, entry) in moved {
            self.index.entries.insert(path, entry);
        }
        // Rebuild path <-> inode names (inodes stay stable for open handles).
        let updates: Vec<(u64, String)> = self
            .by_ino
            .iter()
            .map(|(ino, p)| (*ino, p.clone()))
            .filter(|(_, p)| *p == old_path || p.starts_with(&prefix))
            .map(|(ino, p)| {
                let suffix = p.strip_prefix(&old_path).unwrap_or("");
                (ino, format!("{new_path}{suffix}"))
            })
            .collect();
        for (ino, new_name) in updates {
            if let Some(old_name) = self.by_ino.get(&ino).cloned() {
                self.by_path.remove(&old_name);
            }
            self.by_path.insert(new_name.clone(), ino);
            self.by_ino.insert(ino, new_name);
        }
        self.save_index();
        reply.ok();
    }

    fn open(&mut self, _req: &fuser::Request<'_>, ino: u64, _flags: i32, reply: ReplyOpen) {
        if self.entry(ino).is_none() {
            return reply.error(libc::ENOENT);
        }
        reply.opened(ino, 0);
    }

    fn read(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        offset: i64,
        size: u32,
        _flags: i32,
        _lock_owner: Option<u64>,
        reply: ReplyData,
    ) {
        match self.read_range(ino, offset, size) {
            Ok(data) => reply.data(&data),
            Err(e) => reply.error(e),
        }
    }

    fn write(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        offset: i64,
        data: &[u8],
        _write_flags: u32,
        _flags: i32,
        _lock_owner: Option<u64>,
        reply: ReplyWrite,
    ) {
        let offset = match usize::try_from(offset) {
            Ok(value) => value,
            Err(_) => return reply.error(libc::EINVAL),
        };
        match self.buffer_for_write(ino) {
            Ok(buffer) => {
                let end = offset + data.len();
                if end > buffer.data.len() {
                    buffer.data.resize(end, 0);
                }
                buffer.data[offset..end].copy_from_slice(data);
                buffer.dirty = true;
                reply.written(data.len() as u32);
            }
            Err(e) => reply.error(e),
        }
    }

    fn flush(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        _lock_owner: u64,
        reply: ReplyEmpty,
    ) {
        match self.upload(ino) {
            Ok(_) => reply.ok(),
            Err(e) => reply.error(e),
        }
    }

    fn release(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        _flags: i32,
        _lock_owner: Option<u64>,
        _flush: bool,
        reply: ReplyEmpty,
    ) {
        match self.upload(ino) {
            Ok(_) => reply.ok(),
            Err(e) => reply.error(e),
        }
    }

    fn fsync(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        _datasync: bool,
        reply: ReplyEmpty,
    ) {
        match self.upload(ino) {
            Ok(_) => reply.ok(),
            Err(e) => reply.error(e),
        }
    }

    fn readdir(
        &mut self,
        _req: &fuser::Request<'_>,
        ino: u64,
        _fh: u64,
        offset: i64,
        mut reply: ReplyDirectory,
    ) {
        let Some(path) = self.path_of(ino) else {
            return reply.error(libc::ENOENT);
        };
        if !self.index.entries.get(&path).map(|e| e.is_dir).unwrap_or(false) {
            return reply.error(libc::ENOTDIR);
        }
        let mut list: Vec<(u64, FileType, String)> = Vec::new();
        list.push((ino, FileType::Directory, ".".to_string()));
        let parent_path = parent_of(&path).to_string();
        let parent_ino = self.by_path.get(&parent_path).copied().unwrap_or(1);
        list.push((parent_ino, FileType::Directory, "..".to_string()));
        let kids: Vec<(String, bool)> = self
            .index
            .children(&path)
            .into_iter()
            .map(|child| (child.path.clone(), child.is_dir))
            .collect();
        for (child_path, is_dir) in kids {
            let child_ino = self.register(&child_path);
            list.push((
                child_ino,
                if is_dir {
                    FileType::Directory
                } else {
                    FileType::RegularFile
                },
                child_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&child_path)
                    .to_string(),
            ));
        }
        for (index, (child_ino, kind, name)) in list.into_iter().enumerate().skip(offset.max(0) as usize) {
            if reply.add(child_ino, (index + 1) as i64, kind, name) {
                break;
            }
        }
        reply.ok();
    }

    fn statfs(&mut self, _req: &fuser::Request<'_>, _ino: u64, reply: ReplyStatfs) {
        let used = self.index.total_size();
        let limit = self.cfg.display_limit_gb.saturating_mul(1024 * 1024 * 1024);
        let total = used.saturating_add(limit);
        let bsize = 4096u64;
        let blocks = total / bsize;
        let free = limit / bsize;
        let files = self.index.entries.len() as u64 + 1024;
        reply.statfs(blocks, free, free, files, files, bsize as u32, 255, bsize as u32);
    }

    fn access(&mut self, _req: &fuser::Request<'_>, ino: u64, _mask: i32, reply: ReplyEmpty) {
        if self.entry(ino).is_some() {
            reply.ok();
        } else {
            reply.error(libc::ENOENT);
        }
    }

    fn destroy(&mut self) {
        self.save_index();
    }
}

pub fn run() -> i32 {
    let cfg = Config::load();
    if !cfg.is_connected() {
        mount::append_log("El montaje se detuvo: falta conectar el bot y el canal.");
        return 2;
    }
    let mount_dir = cfg.mount_dir_path();
    if let Err(e) = std::fs::create_dir_all(&mount_dir) {
        mount::append_log(&format!("No pude crear la carpeta de montaje: {e}"));
        return 3;
    }
    mount::append_log(&format!(
        "Iniciando montaje en {} (partes de {} MB)",
        mount_dir.display(),
        cfg.chunk_mb
    ));
    let fs = TeleNubeFs::new(cfg);
    let options = vec![
        MountOption::FSName("telenube".to_string()),
        MountOption::Subtype("telenube".to_string()),
        MountOption::AutoUnmount,
        MountOption::RW,
    ];
    match fuser::mount2(fs, &mount_dir, &options) {
        Ok(_) => {
            mount::append_log("Unidad desmontada.");
            0
        }
        Err(e) => {
            mount::append_log(&format!("No pude montar la unidad: {e}"));
            1
        }
    }
}
