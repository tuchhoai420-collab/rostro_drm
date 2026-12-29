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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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

// Independent expressive channels: smile, frown, brow, lids, tension,
// pitch, roll, vertical gaze and stillness. Profiles are blended, never
// played as fixed animation clips.
type Expression = [f32; 9];
const NEUTRAL: Expression = [0.0; 9];

impl Intention {
    fn expression(self) -> Expression {
        match self {
            Self::Neutral => NEUTRAL,
            Self::Curiosidad => [0.12, 0.0, 0.58, 0.40, 0.0, -0.08, 0.12, 0.05, 0.0],
            Self::Duda => [0.0, 0.14, 0.18, -0.23, 0.12, -0.04, -0.12, -0.15, 0.15],
            Self::Entusiasmo => [0.55, 0.0, 0.45, 0.40, 0.0, 0.08, 0.06, 0.10, 0.0],
            Self::Orgullo => [0.25, 0.0, 0.05, -0.18, 0.05, 0.17, 0.04, 0.05, 0.38],
            Self::Confusion => [0.0, 0.18, -0.45, -0.25, 0.20, -0.04, -0.15, 0.10, 0.1],
            Self::Nervios => [0.0, 0.10, 0.25, 0.22, 0.34, -0.08, 0.04, -0.25, 0.0],
            Self::Carino => [0.38, 0.0, 0.12, -0.31, 0.0, -0.02, 0.11, 0.0, 0.35],
            Self::Enojo => [0.0, 0.23, -0.78, -0.35, 0.65, -0.03, 0.0, 0.0, 0.60],
            Self::Tristeza => [0.0, 0.65, 0.30, -0.43, 0.14, -0.14, -0.03, -0.54, 0.82],
        }
    }

    fn timing(self) -> (f32, f32) {
        // Hold in seconds, then exponential recovery rate.
        match self {
            Self::Neutral => (0.0, 2.0),
            Self::Tristeza => (4.0, 0.21),
            Self::Enojo => (1.8, 0.38),
            Self::Carino | Self::Orgullo => (2.0, 0.48),
            Self::Nervios => (1.2, 0.62),
            _ => (1.2, 0.78),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Personality {
    motion: f32,
    speed: f32,
    warmth: f32,
}

impl Personality {
    pub fn from_name(name: &str) -> Self {
        match name {
            "calma" => Self { motion: 0.65, speed: 0.8, warmth: 0.04 },
            "expresiva" => Self { motion: 1.25, speed: 1.15, warmth: 0.06 },
            _ => Self { motion: 1.0, speed: 1.0, warmth: 0.0 },
        }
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
    personality: Personality,
    intention: Intention,
    expression: Expression,
    expression_target: Expression,
    emotion_at: Instant,
    mood: Affect,
    gaze: [f32; 2],
    next_gaze: Instant,
    next_asymmetry: Instant,
    asymmetry_target: f32,
    last_nod: Option<Instant>,
    blink_duration: f32,
}

impl Engine {
    pub fn new(now: Instant) -> Self {
        Self::with_personality(now, Personality::from_name("natural"))
    }

    pub fn with_personality(now: Instant, personality: Personality) -> Self {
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
            personality,
            intention: Intention::Neutral,
            expression: NEUTRAL,
            expression_target: NEUTRAL,
            emotion_at: now,
            mood: Affect::default(),
            gaze: [0.0; 2],
            next_gaze: now + Duration::from_millis(600),
            next_asymmetry: now,
            asymmetry_target: 0.0,
            last_nod: None,
            blink_duration: 0.205,
        }
    }

    pub fn apply(&mut self, message: Envelope, now: Instant) -> Result<(), &'static str> {
        if message.version != 1 {
            return Err("unsupported protocol version");
        }
        match message.event {
            Event::State { phase, intention } => {
                // Advance old dynamics before changing the intent, not afterwards.
                if now > self.last {
                    self.sample(now);
                }
                let previous_phase = self.phase;
                // A phase refresh must not reset a running utterance or its emotion.
                if self.phase != phase {
                    self.phase = phase;
                    self.phase_at = now;
                    self.lips = [0.0; 3];
                    self.audio_at = None;
                    self.next_gaze = now;
                }
                if let Some(intention) = intention {
                    let same_turn = self.intention == intention
                        && previous_phase == Phase::Thinking && phase == Phase::Speaking
                        && now.saturating_duration_since(self.emotion_at).as_secs_f32() < 2.0;
                    if !same_turn {
                        self.target = intention.affect();
                        self.expression_target = intention.expression();
                        self.emotion_at = now;
                        self.intention = intention;
                    }
                }
            }
            Event::Stimulus { valence, activation, dominance } => {
                if !bounded(valence, -1.0, 1.0)
                    || !bounded(activation, 0.0, 1.0)
                    || !bounded(dominance, -1.0, 1.0) {
                    return Err("invalid stimulus");
                }
                if now > self.last {
                    self.sample(now);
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
                if onset > 0.13 && self.last_nod.is_none_or(|at|
                    now.saturating_duration_since(at) >= Duration::from_millis(420)) {
                    self.pitch_impulse = (-onset * 0.13 * self.personality.motion).max(-0.12);
                    self.last_nod = Some(now);
                }
            }
            Event::Reset => *self = Self::with_personality(now, self.personality),
        }
        Ok(())
    }

    fn random_unit(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / 16_777_216.0
    }

    pub fn sample(&mut self, now: Instant) -> AvatarState {
        let now = now.max(self.last);
        let elapsed = now.saturating_duration_since(self.last).as_secs_f32();
        let dt = elapsed.min(0.1);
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
            self.next_gaze = now;
        }
        // Recovery is wall-clock based, even after a delayed render. Motion
        // separately caps its step so a stalled renderer does not snap the mesh.
        let (hold, recovery) = self.intention.timing();
        let emotion_age = now.saturating_duration_since(self.emotion_at).as_secs_f32();
        let decay_dt = (emotion_age - hold).max(0.0).min(elapsed);
        blend(&mut self.target.valence, 0.0, 0.10, elapsed);
        blend(&mut self.target.activation, 0.12, 0.16, elapsed);
        blend(&mut self.target.dominance, 0.0, 0.10, elapsed);
        blend(&mut self.affect.valence, self.target.valence, 4.0, elapsed);
        blend(&mut self.affect.activation, self.target.activation, 5.0, elapsed);
        blend(&mut self.affect.dominance, self.target.dominance, 3.0, elapsed);
        // Low-amplitude history carries across turns, then fades without input.
        blend(&mut self.mood.valence, self.affect.valence, 0.085, elapsed);
        blend(&mut self.mood.activation, self.affect.activation, 0.085, elapsed);
        blend(&mut self.mood.dominance, self.affect.dominance, 0.085, elapsed);
        for (value, target) in self.expression.iter_mut().zip(self.expression_target.iter_mut()) {
            blend(target, 0.0, recovery, decay_dt);
            blend(value, *target, 4.2 * self.personality.speed, dt);
        }
        let [smile, frown, brow, lids, tension, pitch, roll, gaze_y, stillness] = self.expression;
        let v = self.affect.valence * 0.8 + self.mood.valence * 0.2;
        let a = self.affect.activation * 0.85 + self.mood.activation * 0.15;
        let d = self.affect.dominance * 0.85 + self.mood.dominance * 0.15;
        let motion = self.personality.motion * (1.0 - stillness.clamp(0.0, 0.9));
        // Attention: discrete fixations with dwell time. Gaze leads head
        // movement because its filter is faster; never randomize per frame.
        if now >= self.next_gaze {
            let x = self.random_unit() * 2.0 - 1.0;
            let y = self.random_unit() * 2.0 - 1.0;
            let dwell = self.random_unit();
            let (span, up, base) = match self.phase {
                Phase::Thinking => (0.55, 0.27, 0.9),
                Phase::Listening => (0.10, 0.0, 2.0),
                Phase::Speaking => (0.19, 0.02, 1.5),
                _ => (0.23, 0.0, 1.7),
            };
            let nervous = (a * -d).max(0.0);
            self.gaze = [x * (span + nervous * 0.27) * motion, up + y * 0.10 * motion];
            let duration = (base + dwell * 1.8 + stillness * 2.5 - nervous * 0.6).max(0.45);
            self.next_gaze = now + Duration::from_secs_f32(duration);
        }
        if now >= self.next_asymmetry {
            self.asymmetry_target = (self.random_unit() * 2.0 - 1.0) * 0.15;
            let delay = 1.5 + self.random_unit() * 3.0;
            self.next_asymmetry = now + Duration::from_secs_f32(delay);
        }
        blend(&mut self.pitch_impulse, 0.0, 7.0, dt);
        if now >= self.next_blink {
            self.blink_at = Some(now);
            self.blink_duration = 0.17 + self.random_unit() * 0.09 + stillness * 0.09;
            let jitter = self.random_unit() * 2.0;
            let interval = (2.0 - a * 0.65 + stillness * 2.3 + jitter).max(0.75);
            self.next_blink = now + Duration::from_secs_f32(interval);
        }
        let blink = self.blink_at.map_or(0.0, |at| {
            let u = now.saturating_duration_since(at).as_secs_f32() / self.blink_duration;
            smooth(u / 0.36) * (1.0 - smooth((u - 0.42) / 0.58))
        });
        let (phase_pitch, phase_roll) = match self.phase {
            Phase::Thinking => (0.035, -0.045),
            Phase::Listening => (-0.045, 0.035),
            _ => (0.0, 0.0),
        };
        // Speech accent is reduced by stillness. No lip animation is
        // synthesized from intention, and stale acoustic frames expire.
        let breath = (t * 1.5).sin() as f32;
        let p = &mut self.pose;
        blend(&mut p.visibility, if self.phase == Phase::Idle { 0.0 } else { 1.0 }, 4.0, dt);
        blend(&mut p.offset_y, if self.phase == Phase::Idle { 0.3 } else { 0.0 }, 5.0, dt);
        let speed = self.personality.speed;
        blend(&mut p.gaze_x, self.gaze[0].clamp(-1.0, 1.0), 19.0, dt);
        blend(&mut p.gaze_y, (self.gaze[1] + gaze_y).clamp(-1.0, 1.0), 16.0, dt);
        let yaw = p.gaze_x * 0.29;
        blend(&mut p.yaw, yaw, 3.3 * speed, dt);
        blend(&mut p.pitch, (phase_pitch + pitch + d * 0.06 + self.pitch_impulse * motion + breath * 0.008 * motion).clamp(-0.4, 0.4), 4.0 * speed, dt);
        blend(&mut p.roll, (phase_roll * motion + roll + self.asymmetry_target * 0.09 * motion).clamp(-0.3, 0.3), 3.2 * speed, dt);
        blend(&mut p.smile, (0.045 + self.personality.warmth + v * 0.78 + smile).clamp(0.0, 1.0), 5.0 * speed, dt);
        blend(&mut p.frown, (frown + (-v).max(0.0) * 0.16).clamp(0.0, 1.0), 4.0 * speed, dt);
        blend(&mut p.brow, (a * 0.22 + v * 0.10 + brow).clamp(-1.0, 1.0), 7.0 * speed, dt);
        blend(&mut p.lids, (a * 0.24 - 0.04 + lids).clamp(-1.0, 1.0), 7.0 * speed, dt);
        blend(&mut p.asymmetry, (self.asymmetry_target * motion - d * 0.12 + roll * 0.8).clamp(-1.0, 1.0), 4.0, dt);
        blend(&mut p.tension, (tension + (-v * a).max(0.0) * 0.5).clamp(0.0, 1.0), 6.0, dt);
        // Release immediately after a long stall; otherwise interpolate normally.
        let lip_dt = elapsed.min(0.25);
        blend(&mut p.mouth_open, self.lips[0], 40.0, lip_dt);
        blend(&mut p.mouth_width, self.lips[1], 35.0, lip_dt);
        p.blink = blink;
        p.pulse = 0.94 + 0.035 * breath * motion + 0.20 * p.mouth_open;
        let state = match self.phase {
            Phase::Idle => "idle", Phase::Resting => "reposo", Phase::Listening => "escuchando",
            Phase::Thinking => "pensando", Phase::Speaking => "hablando",
        };
        if p.state != state {
            p.state.clear();
            p.state.push_str(state);
        }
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
    fn run(e: &mut Engine, now: Instant, begin: u64, end: u64) -> AvatarState {
        (begin..=end).map(|i| e.sample(now + Duration::from_millis(i * 16))).last().unwrap()
    }

    #[test]
    fn anger_and_sadness_have_distinct_geometry() {
        let now = Instant::now();
        let mut angry = Engine::new(now);
        let mut sad = Engine::new(now);
        send(&mut angry, 1, Event::State { phase: Phase::Resting, intention: Some(Intention::Enojo) }, now);
        send(&mut sad, 1, Event::State { phase: Phase::Resting, intention: Some(Intention::Tristeza) }, now);
        let a = run(&mut angry, now, 1, 90);
        let b = run(&mut sad, now, 1, 90);
        assert!(a.brow < -0.35 && a.tension > 0.5);
        assert!(b.frown > 0.5 && b.gaze_y < -0.3);
        assert!(a.brow < b.brow && a.frown < b.frown);
    }

    #[test]
    fn emotion_survives_silence_and_transitions_continuously() {
        let now = Instant::now();
        let mut e = Engine::new(now);
        send(&mut e, 1, Event::State { phase: Phase::Thinking, intention: Some(Intention::Tristeza) }, now);
        let early = run(&mut e, now, 1, 60);
        assert!(early.frown > 0.4 && early.mouth_open == 0.0);
        let at = now + Duration::from_millis(960);
        send(&mut e, 1, Event::State { phase: Phase::Resting, intention: None }, at);
        let after = run(&mut e, now, 61, 130);
        assert!(after.frown > 0.45);
        let at = now + Duration::from_millis(2080);
        send(&mut e, 1, Event::State { phase: Phase::Listening, intention: Some(Intention::Carino) }, at);
        let first = e.sample(at + Duration::from_millis(16));
        assert!((first.frown - after.frown).abs() < 0.12);
        let end = run(&mut e, now, 132, 300);
        assert!(end.smile > 0.25 && end.frown < 0.2);
    }

    #[test]
    fn speaking_refresh_keeps_audio_and_reset_keeps_personality() {
        let now = Instant::now();
        let mut e = Engine::with_personality(now, Personality::from_name("calma"));
        send(&mut e, 1, Event::State { phase: Phase::Speaking, intention: None }, now);
        send(&mut e, 1, Event::Audio { opening: 0.8, width: 0.4, onset: 0.5 }, now);
        let at = now + Duration::from_millis(40);
        send(&mut e, 1, Event::State { phase: Phase::Speaking, intention: None }, at);
        assert!(e.sample(at + Duration::from_millis(30)).mouth_open > 0.5);
        send(&mut e, 1, Event::Reset, at + Duration::from_millis(40));
        assert_eq!(e.personality.motion, 0.65);
        assert_eq!(e.sample(at + Duration::from_millis(60)).mouth_open, 0.0);
    }

    #[test]
    fn long_run_is_finite_bounded_and_deterministic() {
        let now = Instant::now();
        let mut a = Engine::new(now);
        let mut b = Engine::new(now);
        for i in 1..=8000 {
            let at = now + Duration::from_millis(i * 16);
            if i % 500 == 0 {
                for e in [&mut a, &mut b] {
                    send(e, 1, Event::Stimulus { valence: -0.5, activation: 0.8, dominance: -0.5 }, at);
                }
            }
            let x = a.sample(at);
            let y = b.sample(at);
            assert_eq!(x.gaze_x, y.gaze_x);
            assert_eq!(x.blink, y.blink);
            assert!([x.gaze_x, x.gaze_y, x.brow, x.lids, x.asymmetry].iter().all(|&v| bounded(v, -1.0, 1.0)));
            assert!([x.blink, x.smile, x.frown, x.tension, x.mouth_open].iter().all(|&v| bounded(v, 0.0, 1.0)));
        }
    }

}
