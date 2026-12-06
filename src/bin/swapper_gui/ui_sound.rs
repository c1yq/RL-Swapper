//! Synthesized ASMR / tactile mechanical switch UI sound engine (zero external audio files,
//! zero extra crate dependencies, polyphonic low-latency WinMM `waveOut` playback that never
//! interrupts `AudioPreviewPlayer`'s `PlaySoundW` stream).

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(all(target_os = "windows", not(test)))]
use std::sync::atomic::AtomicUsize;
#[cfg(all(target_os = "windows", not(test)))]
use std::sync::mpsc::{self, SyncSender};
#[cfg(all(target_os = "windows", not(test)))]
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiSoundKind {
    /// Warm, creamy lubed-PBT mechanical switch "thock" for regular buttons.
    SoftClick,
    /// Deeper, velvety resonant thock + subtle glass-wood overtone for primary CTA buttons.
    PrimaryCta,
    /// Crisp, airy wooden pebble tap for sidebar tabs & segmented filters.
    NavTap,
    /// Tactile upward micro-click for switches toggled ON.
    ToggleOn,
    /// Warm downward micro-thock for switches toggled OFF.
    ToggleOff,
    /// Ultra-subtle whisper tick for list row selection.
    MicroTick,
}

static UI_SOUNDS_ENABLED: AtomicBool = AtomicBool::new(true);
#[cfg(all(target_os = "windows", not(test)))]
static VARIATION_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn set_ui_sounds_enabled(enabled: bool) {
    UI_SOUNDS_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Non-blocking (<100 ns) UI click sound trigger. Safe to call from any egui widget callback.
pub(crate) fn play_ui_sound(kind: UiSoundKind) {
    #[cfg(test)]
    {
        let _ = kind;
        return;
    }
    #[cfg(not(test))]
    {
        if !UI_SOUNDS_ENABLED.load(Ordering::Relaxed) {
            return;
        }
        if std::env::var_os("RL_SWAPPER_SCREENSHOT_DIR").is_some() {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(tx) = get_audio_tx() {
                let _ = tx.try_send(kind);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = kind;
        }
    }
}

/// Synthesizes a short, organic 48 kHz 16-bit stereo ASMR tactile switch waveform.
/// `variant` (0..6) introduces subtle ±3.5% pitch & transient micro-variation so consecutive
/// clicks feel like real lubed PBT mechanical switches rather than repetitive beeps.
pub(crate) fn synthesize_ui_sound_pcm(kind: UiSoundKind, variant: usize) -> Vec<i16> {
    const SR: f32 = 48_000.0;
    const TWO_PI: f32 = std::f32::consts::TAU;

    // Gentle organic pitch detune across 6 variations (-3.2% .. +3.2%)
    let detune_steps = [0.968_f32, 1.018, 0.986, 1.032, 0.976, 1.009];
    let pitch = detune_steps[variant % detune_steps.len()];
    let vel_steps = [0.95_f32, 1.02, 0.98, 1.04, 0.96, 1.00];
    let vel = vel_steps[(variant * 3 + 1) % vel_steps.len()];

    let (dur_ms, body_f0, body_f1, body_tau, click_f, click_tau, click_mix, gain, chime_f, chime_mix) =
        match kind {
            // Creamy PBT mechanical keycap thock: woody low-mid body + short crisp housing pop
            UiSoundKind::SoftClick => (28.0_f32, 235.0, 108.0, 0.0085, 2350.0, 0.0014, 0.24, 0.34, 0.0, 0.0),
            // Primary CTA: deeper resonant marble thock + subtle velvet wooden overtone
            UiSoundKind::PrimaryCta => (40.0, 195.0, 92.0, 0.0115, 2600.0, 0.0016, 0.26, 0.42, 620.0, 0.14),
            // Nav / segmented tab: crisp airy wooden pebble tap
            UiSoundKind::NavTap => (20.0, 325.0, 175.0, 0.0058, 2900.0, 0.0011, 0.22, 0.26, 0.0, 0.0),
            // Switch ON: tactile upward snap-thock
            UiSoundKind::ToggleOn => (24.0, 310.0, 470.0, 0.0068, 3100.0, 0.0012, 0.25, 0.30, 880.0, 0.08),
            // Switch OFF: warm downward thock
            UiSoundKind::ToggleOff => (24.0, 300.0, 165.0, 0.0068, 2100.0, 0.0012, 0.20, 0.28, 0.0, 0.0),
            // List row select: whisper-soft tactile tick
            UiSoundKind::MicroTick => (13.0, 390.0, 230.0, 0.0036, 3300.0, 0.0008, 0.18, 0.17, 0.0, 0.0),
        };

    let n_frames = ((dur_ms * 0.001 * SR).round() as usize).max(64);
    let mut pcm = Vec::with_capacity(n_frames * 2);

    // Deterministic per-variant noise LCG + simple 1-pole bandpass state for crisp woody transient
    let mut rng: u32 = 0x9E37_79B9u32.wrapping_mul((variant as u32).wrapping_add(17));
    let mut lp_state = 0.0_f32;
    let mut hp_prev_in = 0.0_f32;
    let mut hp_prev_out = 0.0_f32;

    let mut phase_body = 0.0_f32;
    let mut phase_harm = 0.0_f32;
    let mut phase_click = 0.0_f32;
    let mut phase_chime = 0.0_f32;

    // Tiny stereo micro-delay buffer (5 samples ≈ 0.10 ms) for subtle ASMR spatial width
    let mut delay_line = [0.0_f32; 6];
    let mut dl_idx = 0usize;

    for i in 0..n_frames {
        let t = i as f32 / SR;
        // Smooth 0.35 ms attack + clean tail fade-out so waveform never pops at endpoints
        let atk = (t / 0.00035).min(1.0);
        let tail_frac = (n_frames - 1 - i) as f32 / (n_frames as f32 * 0.15).max(1.0);
        let tail = tail_frac.clamp(0.0, 1.0);

        // Exponential frequency glide from f0 -> f1 for authentic physical switch cavity pitch drop
        let glide = (-t / (body_tau * 0.65)).exp();
        let freq_body = (body_f1 + (body_f0 - body_f1) * glide) * pitch;
        phase_body += TWO_PI * freq_body / SR;
        phase_harm += TWO_PI * (freq_body * 2.02) / SR;
        let env_body = (-t / body_tau).exp();
        let sig_body = (phase_body.sin() + 0.22 * phase_harm.sin()) * env_body;

        // Short tactile switch-leaf / keycap contact pop (band-limited noise + damped resonant mode)
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = ((rng >> 9) as f32 / 4_194_304.0) - 1.0;
        // High-pass > ~900 Hz then low-pass < ~5.5 kHz so transient sounds woody/creamy, never harsh
        let hp = 0.88 * (hp_prev_out + white - hp_prev_in);
        hp_prev_in = white;
        hp_prev_out = hp;
        lp_state += 0.42 * (hp - lp_state);

        phase_click += TWO_PI * (click_f * pitch) / SR;
        let env_click = (-t / click_tau).exp();
        let sig_click = (0.55 * lp_state + 0.45 * phase_click.sin()) * env_click * click_mix;

        // Optional velvet woody overtone for PrimaryCta / ToggleOn
        let sig_chime = if chime_mix > 0.0 && chime_f > 0.0 {
            phase_chime += TWO_PI * (chime_f * pitch) / SR;
            let env_ch = (-t / (body_tau * 1.15)).exp();
            phase_chime.sin() * env_ch * chime_mix
        } else {
            0.0
        };

        // Gentle soft-clip warmth (`tanh`)
        let mono = ((sig_body + sig_click + sig_chime) * gain * vel * atk * tail * 1.15).tanh();

        let delayed = delay_line[dl_idx];
        delay_line[dl_idx] = mono;
        dl_idx = (dl_idx + 1) % delay_line.len();

        let left = (mono * 0.94 + delayed * 0.06).clamp(-0.98, 0.98);
        let right = (mono * 0.88 + delayed * 0.12).clamp(-0.98, 0.98);

        pcm.push((left * 32767.0).round() as i16);
        pcm.push((right * 32767.0).round() as i16);
    }

    pcm
}

#[cfg(all(target_os = "windows", not(test)))]
mod winmm_backend {
    use super::*;
    use std::ffi::c_void;

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WHDR_PREPARED: u32 = 0x0000_0002;
    const NUM_VOICES: usize = 3;

    #[repr(C)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            phwo: *mut *mut c_void,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveOutPrepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutUnprepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutWrite(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutReset(hwo: *mut c_void) -> u32;
    }

    struct VoiceSlot {
        handle: *mut c_void,
        hdr: Box<WaveHdr>,
        buf: Vec<i16>,
    }

    impl VoiceSlot {
        fn open() -> Option<Self> {
            let fmt = WaveFormatEx {
                w_format_tag: WAVE_FORMAT_PCM,
                n_channels: 2,
                n_samples_per_sec: 48_000,
                n_avg_bytes_per_sec: 48_000 * 4,
                n_block_align: 4,
                w_bits_per_sample: 16,
                cb_size: 0,
            };
            let mut handle: *mut c_void = std::ptr::null_mut();
            let rc = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &fmt, 0, 0, 0) };
            if rc != 0 || handle.is_null() {
                return None;
            }
            Some(Self {
                handle,
                hdr: Box::new(WaveHdr {
                    lp_data: std::ptr::null_mut(),
                    dw_buffer_length: 0,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: WHDR_DONE,
                    dw_loops: 0,
                    lp_next: std::ptr::null_mut(),
                    reserved: 0,
                }),
                buf: Vec::new(),
            })
        }

        fn play(&mut self, samples: &[i16]) {
            unsafe {
                let hdr_ptr: *mut WaveHdr = &mut *self.hdr;
                let hdr_sz = std::mem::size_of::<WaveHdr>() as u32;
                if (self.hdr.dw_flags & WHDR_PREPARED) != 0 {
                    if (self.hdr.dw_flags & WHDR_DONE) == 0 {
                        let _ = waveOutReset(self.handle);
                    }
                    let _ = waveOutUnprepareHeader(self.handle, hdr_ptr, hdr_sz);
                }
                self.buf.clear();
                self.buf.extend_from_slice(samples);
                self.hdr.lp_data = self.buf.as_mut_ptr() as *mut u8;
                self.hdr.dw_buffer_length = (self.buf.len() * std::mem::size_of::<i16>()) as u32;
                self.hdr.dw_flags = 0;
                self.hdr.dw_loops = 0;
                if waveOutPrepareHeader(self.handle, hdr_ptr, hdr_sz) == 0 {
                    let _ = waveOutWrite(self.handle, hdr_ptr, hdr_sz);
                }
            }
        }
    }

    struct SoundBank {
        soft_click: [Vec<i16>; 6],
        primary_cta: [Vec<i16>; 6],
        nav_tap: [Vec<i16>; 6],
        toggle_on: [Vec<i16>; 6],
        toggle_off: [Vec<i16>; 6],
        micro_tick: [Vec<i16>; 6],
    }

    impl SoundBank {
        fn build() -> Self {
            Self {
                soft_click: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::SoftClick, v)),
                primary_cta: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::PrimaryCta, v)),
                nav_tap: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::NavTap, v)),
                toggle_on: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::ToggleOn, v)),
                toggle_off: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::ToggleOff, v)),
                micro_tick: std::array::from_fn(|v| synthesize_ui_sound_pcm(UiSoundKind::MicroTick, v)),
            }
        }

        fn get(&self, kind: UiSoundKind, variant: usize) -> &[i16] {
            let idx = variant % 6;
            match kind {
                UiSoundKind::SoftClick => &self.soft_click[idx],
                UiSoundKind::PrimaryCta => &self.primary_cta[idx],
                UiSoundKind::NavTap => &self.nav_tap[idx],
                UiSoundKind::ToggleOn => &self.toggle_on[idx],
                UiSoundKind::ToggleOff => &self.toggle_off[idx],
                UiSoundKind::MicroTick => &self.micro_tick[idx],
            }
        }
    }

    static AUDIO_TX: OnceLock<Option<SyncSender<UiSoundKind>>> = OnceLock::new();

    pub(super) fn get_audio_tx() -> Option<&'static SyncSender<UiSoundKind>> {
        AUDIO_TX
            .get_or_init(|| {
                let (tx, rx) = mpsc::sync_channel::<UiSoundKind>(12);
                std::thread::Builder::new()
                    .name("rl-swapper-ui-sfx".into())
                    .spawn(move || {
                        let bank = SoundBank::build();
                        let mut voices: Vec<VoiceSlot> =
                            (0..NUM_VOICES).filter_map(|_| VoiceSlot::open()).collect();
                        if voices.is_empty() {
                            return;
                        }
                        let mut next_voice = 0usize;
                        while let Ok(kind) = rx.recv() {
                            let var = VARIATION_COUNTER.fetch_add(1, Ordering::Relaxed);
                            let pcm = bank.get(kind, var);
                            let v_idx = next_voice % voices.len();
                            next_voice = next_voice.wrapping_add(1);
                            voices[v_idx].play(pcm);
                        }
                    })
                    .ok()?;
                Some(tx)
            })
            .as_ref()
    }
}

#[cfg(all(target_os = "windows", not(test)))]
use winmm_backend::get_audio_tx;
