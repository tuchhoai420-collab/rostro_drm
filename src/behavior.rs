//! Small, deterministic, model-independent behavior engine.
//! All timings use monotonic time supplied by the caller.
use crate::ipc::AvatarState;
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Resting,
    Listening,
    Thinking,
    Speaking,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intention {
    Neutral,
    Curiosidad,
    Duda,
    Entusiasmo,
    Orgullo,
    Confusion,
    Nervios,
    #[serde(rename = "cariño")]
    Carino,
    Enojo,
    Tristeza,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    State { phase: Phase, intention: Option<Intention> },
    Stimulus { valence: f32, activation: f32, dominance: f32 },
    Audio { opening: f32, width: f32, onset: f32 },
    Reset,
}

#[derive(Debug, Deserialize)]
pub struct Envelope {
    pub version: u32,
    #[serde(flatten)]
    pub event: Event,
}

#[derive(Clone, Copy, Default)]
struct Affect {
    valence: f32,
    activation: f32,
    dominance: f32,
}

impl Intention {
    fn affect(self) -> Affect {
        let (valence, activation, dominance) = match self {
            Self::Neutral => (0.0, 0.15, 0.0),
            Self::Curiosidad => (0.25, 0.55, 0.15),
            Self::Duda => (-0.15, 0.3, -0.5),
            Self::Entusiasmo => (0.9, 0.85, 0.45),
            Self::Orgullo => (0.6, 0.45, 0.85),
            Self::Confusion => (-0.35, 0.4, -0.55),
            Self::Nervios => (-0.4, 0.9, -0.7),
            Self::Carino => (0.8, 0.25, 0.05),
            Self::Enojo => (-0.8, 0.8, 0.7),
            Self::Tristeza => (-0.8, 0.1, -0.7),
        };
        Affect { valence, activation, dominance }
    }
}

fn blend(value: &mut f32, target: f32, rate: f32, dt: f32) {
    *value += (target - *value) * (1.0 - (-rate * dt).exp());
}

fn bounded(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn smooth(v: f32) -> f32 {
    let t = v.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Engine {
    phase: Phase,
    phase_at: Instant,
    epoch: Instant,
    last: Instant,
    target: Affect,
    affect: Affect,
    pose: AvatarState,
    lips: [f32; 3],
    audio_at: Option<Instant>,
    blink_at: Option<Instant>,
    next_blink: Instant,
    random: u32,
    pitch_impulse: f32,
}

impl Engine {
    pub fn new(now: Instant) -> Self {
        Self {
            phase: Phase::Resting,
            phase_at: now,
            epoch: now,
            last: now,
            target: Affect::default(),
            affect: Affect::default(),
            pose: AvatarState::default(),
            lips: [0.0; 3],
            audio_at: None,
            blink_at: None,
            next_blink: now + Duration::from_millis(1800),
            random: 0xA341_316C,
            pitch_impulse: 0.0,
        }
    }

    pub fn apply(&mut self, message: Envelope, now: Instant) -> Result<(), &'static str> {
        if message.version != 1 {
            return Err("unsupported protocol version");
        }
        match message.event {
            Event::State { phase, intention } => {
                self.phase = phase;
                self.phase_at = now;
                self.lips = [0.0; 3];
                self.audio_at = None;
                if let Some(intention) = intention {
                    self.target = intention.affect();
                }
            }
            Event::Stimulus { valence, activation, dominance } => {
                if !bounded(valence, -1.0, 1.0)
                    || !bounded(activation, 0.0, 1.0)
                    || !bounded(dominance, -1.0, 1.0) {
                    return Err("invalid stimulus");
                }
                self.target.valence = (self.target.valence + valence).clamp(-1.0, 1.0);
                self.target.activation = (self.target.activation + activation).clamp(0.0, 1.0);
                self.target.dominance = (self.target.dominance + dominance).clamp(-1.0, 1.0);
            }
            Event::Audio { opening, width, onset } => {
                if ![opening, width, onset].iter().all(|&v| bounded(v, 0.0, 1.0)) {
                    return Err("invalid audio features");
                }
                if self.phase != Phase::Speaking {
                    return Ok(());
                }
                self.lips = [opening, width, onset];
                self.audio_at = Some(now);
                if onset > 0.04 {
                    self.pitch_impulse = (self.pitch_impulse - onset * 0.18).max(-0.12);
                }
            }
            Event::Reset => *self = Self::new(now),
        }
        Ok(())
    }

    pub fn sample(&mut self, now: Instant) -> AvatarState {
        let dt = now.saturating_duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        let age = now.saturating_duration_since(self.phase_at).as_secs_f32();
        let t = now.saturating_duration_since(self.epoch).as_secs_f64();
        let audio_age = self.audio_at.map_or(age, |at| now.saturating_duration_since(at).as_secs_f32());
        if audio_age > 0.12 {
            self.lips = [0.0; 3];
        }
        if self.phase == Phase::Speaking && audio_age > 2.0 {
            self.phase = Phase::Resting;
            self.phase_at = now;
        }
        // Affective state has a fast response and a slower homeostatic recovery.
        blend(&mut self.target.valence, 0.0, 0.10, dt);
        blend(&mut self.target.activation, 0.12, 0.16, dt);
        blend(&mut self.target.dominance, 0.0, 0.10, dt);
        blend(&mut self.affect.valence, self.target.valence, 4.0, dt);
        blend(&mut self.affect.activation, self.target.activation, 5.0, dt);
        blend(&mut self.affect.dominance, self.target.dominance, 3.0, dt);
        let v = self.affect.valence;
        let a = self.affect.activation;
        let d = self.affect.dominance;
        let (gx, gy, pitch, roll) = match self.phase {
            Phase::Thinking => (0.55 * (t * 0.7).sin() as f32, 0.32, 0.07, -0.09),
            Phase::Listening => (0.0, 0.0, -0.06, 0.06),
            _ => (0.08 * (t * 0.9).sin() as f32, 0.03 * (t * 0.5).sin() as f32, 0.0, 0.0),
        };
        blend(&mut self.pitch_impulse, 0.0, 7.0, dt);
        if now >= self.next_blink {
            self.blink_at = Some(now);
            self.random ^= self.random << 13;
            self.random ^= self.random >> 17;
            self.random ^= self.random << 5;
            let jitter = (self.random % 1200) as f32 / 1000.0;
            self.next_blink = now + Duration::from_secs_f32(2.4 - a * 0.8 + jitter);
        }
        let blink = self.blink_at.map_or(0.0, |at| {
            let elapsed = now.saturating_duration_since(at).as_secs_f32();
            smooth(elapsed / 0.075) * (1.0 - smooth((elapsed - 0.085) / 0.12))
        });
        let p = &mut self.pose;
        blend(&mut p.visibility, if self.phase == Phase::Idle { 0.0 } else { 1.0 }, 4.0, dt);
        blend(&mut p.offset_y, if self.phase == Phase::Idle { 0.3 } else { 0.0 }, 5.0, dt);
        blend(&mut p.yaw, gx * 0.24 + 0.018 * (t * 1.2).sin() as f32, 6.0, dt);
        blend(&mut p.pitch, pitch + d * 0.16 + self.pitch_impulse + 0.012 * (t * 1.9).sin() as f32, 6.0, dt);
        blend(&mut p.roll, roll + 0.04 * (t * 0.6).sin() as f32, 5.0, dt);
        blend(&mut p.gaze_x, gx, 19.0, dt);
        blend(&mut p.gaze_y, gy, 19.0, dt);
        blend(&mut p.smile, (0.06 + v * 0.75).clamp(0.0, 1.0), 5.0, dt);
        blend(&mut p.brow, (a * 0.5 + v * 0.35 + d * 0.2).clamp(-1.0, 1.0), 8.0, dt);
        blend(&mut p.lids, (a * 0.65 - d * 0.3 - 0.12).clamp(-1.0, 1.0), 8.0, dt);
        blend(&mut p.asymmetry, (0.12 * (t * 0.49).sin() as f32 - d * 0.15).clamp(-1.0, 1.0), 5.0, dt);
        blend(&mut p.tension, (-v * a).clamp(0.0, 1.0), 6.0, dt);
        blend(&mut p.mouth_open, self.lips[0], 40.0, dt);
        blend(&mut p.mouth_width, self.lips[1], 35.0, dt);
        p.blink = blink;
        p.pulse = 0.93 + 0.05 * (t * 2.0).sin() as f32 + 0.25 * p.mouth_open;
        p.state = match self.phase {
            Phase::Idle => "idle", Phase::Resting => "reposo", Phase::Listening => "escuchando",
            Phase::Thinking => "pensando", Phase::Speaking => "hablando",
        }.to_owned();
        p.last_update = Some(now);
        p.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(engine: &mut Engine, version: u32, event: Event, now: Instant) {
        engine.apply(Envelope { version, event }, now).unwrap();
    }

    #[test]
    fn autonomous_blinks_without_a_client() {
        let now = Instant::now();
        let mut e = Engine::new(now);
        let mut peak: f32 = 0.0;
        for i in 0..240 {
            let p = e.sample(now + Duration::from_millis(i * 16));
            peak = peak.max(p.blink);
            assert!(p.visibility > 0.99);
        }
        assert!(peak > 0.95);
    }

    #[test]
    fn speech_watchdog_releases_lips() {
        let now = Instant::now();
        let mut e = Engine::new(now);
        send(&mut e, 1, Event::State { phase: Phase::Speaking, intention: None }, now);
        send(&mut e, 1, Event::Audio { opening: 1.0, width: 0.5, onset: 0.2 }, now);
        assert!(e.sample(now + Duration::from_millis(50)).mouth_open > 0.8);
        let p = e.sample(now + Duration::from_secs(3));
        assert!(p.mouth_open < 0.03 && p.state == "reposo");
    }

    #[test]
    fn rejects_bad_values_and_versions() {
        let now = Instant::now();
        let mut e = Engine::new(now);
        assert!(e.apply(Envelope { version: 2, event: Event::Reset }, now).is_err());
        assert!(e.apply(Envelope { version: 1, event: Event::Stimulus {
            valence: f32::NAN, activation: 0.2, dominance: 0.0,
        } }, now).is_err());
    }

    #[test]
    fn emotion_is_continuous_and_recovers() {
        let now = Instant::now();
        let mut e = Engine::new(now);
        send(&mut e, 1, Event::Stimulus { valence: 1.0, activation: 0.8, dominance: 0.3 }, now);
        let early = (1..60).map(|i| e.sample(now + Duration::from_millis(i * 16))).last().unwrap();
        assert!(early.smile > 0.5);
        let late = (60..4000).map(|i| e.sample(now + Duration::from_millis(i * 16))).last().unwrap();
        assert!(late.smile < 0.1);
    }
}
