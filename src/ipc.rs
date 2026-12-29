use serde::Deserialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use crate::behavior::{Engine, Envelope, Personality};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub fn socket_path() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("ROSTRO_SOCKET") {
        return Ok(PathBuf::from(path));
    }
    let root = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR or HOME required"))?;
    fs::create_dir_all(&root)?;
    let dir = root.join("rostro");
    use std::os::unix::fs::DirBuilderExt;
    match fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "rostro runtime directory must be private (0700)"));
    }
    Ok(dir.join("rostro.sock"))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AvatarState {
    pub mouth_open: f32,
    pub mouth_width: f32,
    pub pulse: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub smile: f32,
    pub frown: f32,
    pub tension: f32,
    pub gaze_y: f32,
    pub gaze_x: f32,
    pub lids: f32,
    pub asymmetry: f32,
    pub brow: f32,
    pub blink: f32,
    pub visibility: f32,
    pub offset_y: f32,
    pub state: String,
    #[serde(skip)]
    pub last_update: Option<Instant>,
}

impl Default for AvatarState {
    fn default() -> Self {
        Self {
            mouth_open: 0.0,
            mouth_width: 0.0,
            pulse: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            smile: 0.0,
            frown: 0.0,
            tension: 0.0,
            gaze_y: 0.0,
            gaze_x: 0.0,
            lids: 0.0,
            asymmetry: 0.0,
            brow: 0.0,
            blink: 0.0,
            visibility: 1.0,
            offset_y: 0.0,
            state: "idle".to_string(),
            last_update: None,
        }
    }
}

impl AvatarState {
    pub fn follow(&mut self, target: &Self) {
        // Evitar que un emisor interrumpido deje la boca abierta.
        let stale = target
            .last_update
            .is_some_and(|t| t.elapsed() > Duration::from_millis(250));
        let open = if stale { 0.0 } else { target.mouth_open };
        let width = if stale { 0.0 } else { target.mouth_width };
        self.mouth_open += (open - self.mouth_open) * 0.82;
        self.mouth_width += (width - self.mouth_width) * 0.75;
        self.pulse += (target.pulse - self.pulse) * 0.20;
        self.yaw += (target.yaw - self.yaw) * 0.12;
        self.pitch += (target.pitch - self.pitch) * 0.12;
        self.roll += (target.roll - self.roll) * 0.10;
        self.smile += (target.smile - self.smile) * 0.12;
        self.frown += (target.frown - self.frown) * 0.12;
        self.blink = if stale { 0.0 } else { target.blink };
        self.gaze_x += (target.gaze_x - self.gaze_x) * 0.58;
        self.gaze_y += (target.gaze_y - self.gaze_y) * 0.58;
        self.brow += (target.brow - self.brow) * 0.38;
        self.asymmetry += (target.asymmetry - self.asymmetry) * 0.32;
        self.lids += (target.lids - self.lids) * 0.45;
        self.tension += (target.tension - self.tension) * 0.45;
        self.visibility += (target.visibility - self.visibility) * 0.05;
        self.offset_y += (target.offset_y - self.offset_y) * 0.06;
    }
}

/// Last legacy frame wins for compatibility; versioned events return to native behavior.
pub struct Runtime {
    engine: Engine,
    legacy: Option<AvatarState>,
}

impl Runtime {
    pub fn new() -> Self {
        let now = Instant::now();
        let engine = match std::env::var("ROSTRO_PERSONALITY") {
            Ok(name) => Engine::with_personality(now, Personality::from_name(&name)),
            Err(_) => Engine::new(now),
        };
        Self { engine, legacy: None }
    }

    pub fn sample(&mut self, now: Instant) -> AvatarState {
        if let Some(pose) = &self.legacy {
            if pose.last_update.is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_millis(250)) {
                return pose.clone();
            }
            if pose.last_update.is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_secs(2)) {
                let mut stale = pose.clone();
                stale.mouth_open = 0.0;
                stale.mouth_width = 0.0;
                stale.blink = 0.0;
                return stale;
            }
            self.legacy = None;
        }
        self.engine.sample(now)
    }

    fn receive(&mut self, packet: &[u8], now: Instant) -> Result<(), &'static str> {
        let value: serde_json::Value = serde_json::from_slice(packet).map_err(|_| "invalid JSON")?;
        if value.get("version").is_some() || value.get("type").is_some() {
            let event: Envelope = serde_json::from_value(value).map_err(|_| "invalid event")?;
            self.engine.apply(event, now)?;
            self.legacy = None;
            return Ok(());
        }
        if !value.is_object() || value.get("mouth_open").is_none() || value.get("state").is_none() {
            return Err("invalid legacy pose");
        }
        let mut p: AvatarState = serde_json::from_value(value).map_err(|_| "invalid pose")?;
        p.mouth_open = p.mouth_open.clamp(0.0, 1.0);
        p.mouth_width = p.mouth_width.clamp(0.0, 1.0);
        p.pulse = p.pulse.clamp(0.1, 1.8);
        p.yaw = p.yaw.clamp(-1.0, 1.0);
        p.pitch = p.pitch.clamp(-0.8, 0.8);
        p.roll = p.roll.clamp(-0.5, 0.5);
        p.smile = p.smile.clamp(0.0, 1.0);
        p.frown = p.frown.clamp(0.0, 1.0);
        p.tension = p.tension.clamp(0.0, 1.0);
        p.gaze_x = p.gaze_x.clamp(-1.0, 1.0);
        p.gaze_y = p.gaze_y.clamp(-1.0, 1.0);
        p.lids = p.lids.clamp(-1.0, 1.0);
        p.asymmetry = p.asymmetry.clamp(-1.0, 1.0);
        p.brow = p.brow.clamp(-1.0, 1.0);
        p.blink = p.blink.clamp(0.0, 1.0);
        p.visibility = p.visibility.clamp(0.0, 1.0);
        p.offset_y = p.offset_y.clamp(-1.0, 1.0);
        p.last_update = Some(now);
        self.legacy = Some(p);
        Ok(())
    }
}

pub struct Listener {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    path: PathBuf,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

pub fn spawn_ipc_listener(shared: Arc<Mutex<Runtime>>) -> io::Result<Listener> {
    let path = socket_path()?;
    // Do not unlink an existing endpoint: a second daemon must not steal it.
    let socket = UnixDatagram::bind(&path)?;
    if let Err(error) = fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .and_then(|_| socket.set_read_timeout(Some(Duration::from_millis(50)))) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    eprintln!("[IPC] Escuchando en {}", path.display());
    let stop = Arc::new(AtomicBool::new(false));
    let running = Arc::clone(&stop);
    let worker = thread::spawn(move || {
        // Receive one extra byte so oversize/truncated frames are never interpreted.
        let mut buf = [0u8; 4097];
        while !running.load(Ordering::Acquire) {
            match socket.recv(&mut buf) {
                Ok(n) if n > 0 && n <= 4096 => {
                    if let Ok(mut guard) = shared.lock() {
                        let _ = guard.receive(&buf[..n], Instant::now());
                    }
                }
                Ok(_) => {},
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => {},
                Err(e) => {
                    eprintln!("[IPC] Error: {e}");
                    break;
                }
            }
        }
    });
    Ok(Listener { stop, worker: Some(worker), path })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_protocol_and_legacy_handoff() {
        let now = Instant::now();
        let mut rt = Runtime::new();
        rt.receive(br#"{"state":"hablando","mouth_open":0.8}"#, now).unwrap();
        assert_eq!(rt.sample(now).mouth_open, 0.8);
        assert_eq!(rt.sample(now + Duration::from_secs(1)).mouth_open, 0.0);
        assert_eq!(rt.sample(now + Duration::from_secs(3)).state, "reposo");
        rt.receive(br#"{"version":1,"type":"state","phase":"thinking"}"#, now).unwrap();
        assert_eq!(rt.sample(now).state, "pensando");
        assert!(rt.receive(br#"{"version":2,"type":"reset"}"#, now).is_err());
        assert!(rt.receive(br#"{"nonsense":true}"#, now).is_err());
    }

    #[test]
    fn interrupted_speech_releases_the_lips() {
        let mut current = AvatarState::default();
        let mut voice = AvatarState {
            mouth_open: 1.0,
            mouth_width: 0.9,
            last_update: Some(Instant::now()),
            ..Default::default()
        };
        current.follow(&voice);
        assert!(current.mouth_open > 0.8 && current.mouth_width > 0.6);
        voice.last_update = Some(Instant::now() - Duration::from_secs(1));
        for _ in 0..4 {
            current.follow(&voice);
        }
        assert!(current.mouth_open < 0.01 && current.mouth_width < 0.01);
    }
}
