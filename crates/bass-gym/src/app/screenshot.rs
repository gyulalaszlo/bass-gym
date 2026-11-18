//! Debugging aids. `BASS_GYM_SCREENSHOT=<file.ppm>` saves the window after a few frames
//! and quits (`BASS_GYM_EXERCISE=<id>` picks the exercise shown, `BASS_GYM_PREFS=<page
//! id>` opens the preferences).
//!
//! `BASS_GYM_RECORD=<dir>` saves `frame-00001.png`, ... instead, one per frame, for
//! `BASS_GYM_RECORD_SECONDS` (10) at `BASS_GYM_RECORD_FPS` (15), then quits. It also
//! sets the demo's clock ([`Screenshot::demo_time`]) to one step per saved frame, so a
//! recording plays smoothly however long each capture takes.

use std::path::PathBuf;
use std::time::Instant;

use bg_ui::egui;

/// Frames drawn before the first is saved, while the window settles.
const WARM_UP_SECONDS: f32 = 1.0;

enum Mode {
    Single(PathBuf),
    Frames {
        dir: PathBuf,
        fps: f64,
        total: u32,
        saved: u32,
    },
}

pub struct Screenshot {
    mode: Mode,
    started: Instant,
    requested: bool,
}

fn env_num(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v: &f64| *v > 0.0)
        .unwrap_or(default)
}

impl Screenshot {
    pub fn from_env() -> Option<Self> {
        let mode = if let Some(dir) = std::env::var_os("BASS_GYM_RECORD") {
            let fps = env_num("BASS_GYM_RECORD_FPS", 15.0);
            let seconds = env_num("BASS_GYM_RECORD_SECONDS", 10.0);
            Mode::Frames {
                dir: PathBuf::from(dir),
                fps,
                total: (fps * seconds).ceil() as u32,
                saved: 0,
            }
        } else {
            Mode::Single(PathBuf::from(std::env::var_os("BASS_GYM_SCREENSHOT")?))
        };
        Some(Self {
            mode,
            started: Instant::now(),
            requested: false,
        })
    }

    /// While recording frames: the time the next saved frame shows, in seconds.
    pub fn demo_time(&self) -> Option<f64> {
        match self.mode {
            Mode::Frames { fps, saved, .. } => Some(saved as f64 / fps),
            Mode::Single(_) => None,
        }
    }

    /// Call every frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        let delay = match self.mode {
            Mode::Single(_) => 2.0,
            Mode::Frames { .. } => WARM_UP_SECONDS,
        };
        if !self.requested && self.started.elapsed().as_secs_f32() > delay {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        let Some(image) = image else {
            return;
        };
        let done = match &mut self.mode {
            Mode::Single(path) => {
                let mut ppm = format!("P6 {} {} 255\n", image.size[0], image.size[1]).into_bytes();
                image
                    .pixels
                    .iter()
                    .for_each(|p| ppm.extend_from_slice(&[p.r(), p.g(), p.b()]));
                match std::fs::write(&*path, ppm) {
                    Ok(()) => log::info!("screenshot saved to {}", path.display()),
                    Err(e) => log::warn!("couldn't save the screenshot: {e}"),
                }
                true
            }
            Mode::Frames {
                dir, total, saved, ..
            } => {
                *saved += 1;
                let path = dir.join(format!("frame-{saved:05}.png"));
                let rgb: Vec<u8> = image
                    .pixels
                    .iter()
                    .flat_map(|p| [p.r(), p.g(), p.b()])
                    .collect();
                let [w, h] = image.size.map(|n| n as u32);
                let saved_ok = std::fs::create_dir_all(&*dir).is_ok()
                    && image::save_buffer(&path, &rgb, w, h, image::ColorType::Rgb8)
                        .inspect_err(|e| log::warn!("couldn't save {}: {e}", path.display()))
                        .is_ok();
                self.requested = false;
                if *saved >= *total {
                    log::info!("{saved} frames saved to {}", dir.display());
                }
                !saved_ok || *saved >= *total
            }
        };
        if done {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        }
    }
}
