mod behavior;
mod ipc;
mod mask;
mod render;

use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{connector, Device as ControlDevice};
use drm::Device;
use std::fs::{File, OpenOptions};
use std::os::unix::io::{AsFd, BorrowedFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Device for Card {}
impl ControlDevice for Card {}

fn open_drm_card() -> Card {
    for path in ["/dev/dri/card0", "/dev/dri/card1"] {
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(path) {
            eprintln!("[DRM] Abierto {}", path);
            return Card(file);
        }
    }
    panic!("No se pudo abrir /dev/dri/card0 ni /dev/dri/card1.");
}

fn draw_avatar(
    shared_state: &Mutex<ipc::Runtime>,
    current: &mut ipc::AvatarState,
    mesh: &mut mask::MaskMesh,
    pixmap: &mut Pixmap,
    points: &mut Vec<mask::ProjectedPoint>,
) {
    let target = shared_state.lock().map(|mut g| g.sample(Instant::now())).unwrap_or_default();

    current.follow(&target);
    mesh.project_into(pixmap.width() as f32, pixmap.height() as f32, current, points);
    render::draw_frame(pixmap, mesh, points, current.pulse, current.visibility);
}

fn preview() -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut player = Command::new("mpv")
        .args([
            "--no-config",
            "--no-terminal",
            "--no-cache",
            "--untimed",
            "--title=Rostro · Demo en vivo",
            "--demuxer=rawvideo",
            "--demuxer-rawvideo-w=640",
            "--demuxer-rawvideo-h=640",
            "--demuxer-rawvideo-mp-format=rgba",
            "--demuxer-rawvideo-fps=60",
            "-",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut pipe = player.stdin.take().unwrap();
    let shared_state = Arc::new(Mutex::new(ipc::Runtime::new()));
    let _listener = ipc::spawn_ipc_listener(Arc::clone(&shared_state))?;
    let mut current = ipc::AvatarState::default();
    let mut mesh = mask::MaskMesh::configured();
    let mut points = Vec::with_capacity(64);
    let mut pixmap = Pixmap::new(640, 640).unwrap();
    let interval = Duration::from_nanos(1_000_000_000 / 60);
    loop {
        let start = Instant::now();
        draw_avatar(&shared_state, &mut current, &mut mesh, &mut pixmap, &mut points);
        if let Err(error) = pipe.write_all(pixmap.data()) {
            player.wait()?;
            return if error.kind() == std::io::ErrorKind::BrokenPipe {
                Ok(())
            } else {
                Err(error)
            };
        }
        std::thread::sleep(interval.saturating_sub(start.elapsed()));
    }
}

fn headless(frames: usize) -> std::io::Result<()> {
    let shared_state = Arc::new(Mutex::new(ipc::Runtime::new()));
    let _listener = ipc::spawn_ipc_listener(Arc::clone(&shared_state))?;
    let mut current = ipc::AvatarState::default();
    let mut mesh = mask::MaskMesh::configured();
    let mut points = Vec::with_capacity(64);
    let mut pixmap = Pixmap::new(640, 640).expect("pixmap");
    let interval = Duration::from_nanos(1_000_000_000 / 60);
    for _ in 0..frames {
        let start = Instant::now();
        draw_avatar(&shared_state, &mut current, &mut mesh, &mut pixmap, &mut points);
        std::thread::sleep(interval.saturating_sub(start.elapsed()));
    }
    Ok(())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--headless") {
        let frames = std::env::args().nth(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(600);
        if let Err(e) = headless(frames) {
            eprintln!("Error en modo headless: {e}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--ventana") {
        if let Err(error) = preview() {
            eprintln!("Error al abrir la ventana con mpv: {error}");
            std::process::exit(1);
        }
        return;
    }
    let card = open_drm_card();
    let res = card
        .resource_handles()
        .expect("No se pudieron leer los recursos DRM");

    let con_info = res
        .connectors()
        .iter()
        .filter_map(|&c| card.get_connector(c, true).ok())
        .find(|c| c.state() == connector::State::Connected)
        .expect("No hay monitor/TV conectado en DRM");

    let mode = con_info.modes()[0];
    let (width, height) = (mode.size().0 as u32, mode.size().1 as u32);
    eprintln!(
        "[DRM] Modo: {}x{} (doble buffer, control externo)",
        width, height
    );

    let crtc_handle = res
        .crtcs()
        .first()
        .copied()
        .expect("No hay CRTC disponible");

    let mut dbs = [
        card.create_dumb_buffer((width, height), DrmFourcc::Xrgb8888, 32)
            .expect("No se pudo crear dumb buffer 0"),
        card.create_dumb_buffer((width, height), DrmFourcc::Xrgb8888, 32)
            .expect("No se pudo crear dumb buffer 1"),
    ];
    let fbs = [
        card.add_framebuffer(&dbs[0], 24, 32)
            .expect("No se pudo registrar fb 0"),
        card.add_framebuffer(&dbs[1], 24, 32)
            .expect("No se pudo registrar fb 1"),
    ];

    let mut front = 0usize;
    card.set_crtc(
        crtc_handle,
        Some(fbs[front]),
        (0, 0),
        &[con_info.handle()],
        Some(mode),
    )
    .expect("No se pudo tomar control del CRTC");

    let shared_state = Arc::new(Mutex::new(ipc::Runtime::new()));
    let _listener = ipc::spawn_ipc_listener(Arc::clone(&shared_state)).expect("No se pudo iniciar IPC");

    let mut mesh = mask::MaskMesh::configured();
    let mut points = Vec::with_capacity(64);
    let mut pixmap = Pixmap::new(width, height).expect("No se pudo crear pixmap");
    let frame_time = Duration::from_nanos(1_000_000_000 / 60);

    let mut current = ipc::AvatarState::default();

    loop {
        let loop_start = Instant::now();
        let back = 1 - front;

        draw_avatar(&shared_state, &mut current, &mut mesh, &mut pixmap, &mut points);

        let pitch = dbs[back].pitch() as usize;
        let mut map = card.map_dumb_buffer(&mut dbs[back]).expect("No se pudo mapear el framebuffer");
        let stride = width as usize * 4;
        assert!(pitch >= stride, "Stride DRM inválido");
        for (src, dst) in pixmap.data().chunks_exact(stride).zip(map.as_mut().chunks_exact_mut(pitch)) {
            for (s, d) in src.as_chunks::<4>().0.iter().zip(dst[..stride].as_chunks_mut::<4>().0.iter_mut()) {
                *d = [s[2], s[1], s[0], 255];
            }
        }
        drop(map);

        card.set_crtc(
            crtc_handle,
            Some(fbs[back]),
            (0, 0),
            &[con_info.handle()],
            Some(mode),
        ).expect("No se pudo actualizar el CRTC");
        front = back;

        let elapsed = loop_start.elapsed();
        if elapsed < frame_time {
            std::thread::sleep(frame_time - elapsed);
        }
    }
}
