//! Uniform, zero-miss OLED terminal click sound engine.
//!
//! Uses a single continuous 48 kHz 16-bit stereo WinMM `waveOut` event-driven ring buffer
//! (256 frames ≈ 5.3 ms per block) so Windows WASAPI never puts the endpoint to sleep and
//! every button click triggers the exact same crisp terminal click with <6 ms latency and
//! zero interference with `AudioPreviewPlayer`'s `PlaySoundW` stream.

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(all(target_os = "windows", not(test)))]
use std::sync::atomic::AtomicU32;
#[cfg(all(target_os = "windows", not(test)))]
use std::sync::OnceLock;

static UI_SOUNDS_ENABLED: AtomicBool = AtomicBool::new(true);
static SOUND_PLAYED_THIS_FRAME: AtomicBool = AtomicBool::new(false);
#[cfg(all(target_os = "windows", not(test)))]
static PENDING_CLICKS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn set_ui_sounds_enabled(enabled: bool) {
    UI_SOUNDS_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Resets the per-frame deduplication guard at the start of each `egui` frame so a single
/// mouse click never triggers twice even when both a widget helper and global fallback observe it.
pub(crate) fn begin_ui_sound_frame() {
    SOUND_PLAYED_THIS_FRAME.store(false, Ordering::Relaxed);
}

pub(crate) fn sound_played_this_frame() -> bool {
    SOUND_PLAYED_THIS_FRAME.load(Ordering::Relaxed)
}

/// Triggers the uniform terminal click sound (non-blocking, <100 ns, deduplicated per frame).
pub(crate) fn play_ui_click() {
    #[cfg(test)]
    {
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
        if SOUND_PLAYED_THIS_FRAME.swap(true, Ordering::Relaxed) {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            winmm_stream::ensure_started();
            // Cap burst backlog to 4 overlapping clicks
            if PENDING_CLICKS.load(Ordering::Relaxed) < 4 {
                PENDING_CLICKS.fetch_add(1, Ordering::Release);
            }
        }
    }
}

/// Synthesizes the single crisp, uniform 48 kHz stereo OLED terminal click waveform (~16 ms):
/// tight digital-mechanical transient + clean damped terminal tick resonance, zero randomness.
pub(crate) fn synthesize_terminal_click_pcm() -> Vec<i16> {
    const SR: f32 = 48_000.0;
    const TWO_PI: f32 = std::f32::consts::TAU;
    const DUR_MS: f32 = 16.5;

    let n_frames = ((DUR_MS * 0.001 * SR).round() as usize).max(64);
    let mut pcm = Vec::with_capacity(n_frames * 2);

    let mut phase_tick = 0.0_f32;
    let mut phase_hi = 0.0_f32;
    let mut phase_sub = 0.0_f32;

    for i in 0..n_frames {
        let t = i as f32 / SR;
        // Ultra-fast 0.18 ms attack + smooth tail fade-out so waveform never pops
        let atk = (t / 0.00018).min(1.0);
        let tail = ((n_frames - 1 - i) as f32 / (n_frames as f32 * 0.22).max(1.0)).clamp(0.0, 1.0);

        // Crisp terminal click primary tone: tight pitch drop 1180 Hz -> 540 Hz (tau = 3.2 ms)
        let f_tick = 540.0 + 640.0 * (-t / 0.0018).exp();
        phase_tick += TWO_PI * f_tick / SR;
        let env_tick = (-t / 0.0034).exp();
        let sig_tick = phase_tick.sin() * env_tick * 0.62;

        // Sharp tactile terminal key-edge transient at 2650 Hz (tau = 0.85 ms)
        phase_hi += TWO_PI * 2650.0 / SR;
        let env_hi = (-t / 0.00085).exp();
        let sig_hi = phase_hi.sin() * env_hi * 0.34;

        // Subtle grounded low-mid punch at 260 Hz (tau = 4.2 ms) so it sounds solid, never tinny
        phase_sub += TWO_PI * 260.0 / SR;
        let env_sub = (-t / 0.0042).exp();
        let sig_sub = phase_sub.sin() * env_sub * 0.28;

        let sample = ((sig_tick + sig_hi + sig_sub) * 0.38 * atk * tail).clamp(-0.95, 0.95);
        let s16 = (sample * 32767.0).round() as i16;
        pcm.push(s16);
        pcm.push(s16);
    }

    pcm
}

#[cfg(all(target_os = "windows", not(test)))]
mod winmm_stream {
    use super::*;
    use std::ffi::c_void;

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const CALLBACK_EVENT: u32 = 0x0005_0000;
    const WHDR_DONE: u32 = 0x0000_0001;
    const BLOCK_FRAMES: usize = 256; // 5.33 ms at 48 kHz
    const NUM_BLOCKS: usize = 4;
    const MAX_VOICES: usize = 6;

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
        fn waveOutClose(hwo: *mut c_void) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(
            lp_event_attributes: *mut c_void,
            b_manual_reset: i32,
            b_initial_state: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn WaitForSingleObject(h_handle: *mut c_void, dw_milliseconds: u32) -> u32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    static STARTED: OnceLock<()> = OnceLock::new();

    pub(super) fn ensure_started() {
        STARTED.get_or_init(|| {
            let _ = std::thread::Builder::new()
                .name("rl-swapper-terminal-sfx".into())
                .spawn(audio_thread_main);
        });
    }

    fn audio_thread_main() {
        let click_pcm = synthesize_terminal_click_pcm();
        let click_frames = click_pcm.len() / 2;

        let event = unsafe { CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null()) };
        if event.is_null() {
            return;
        }

        let fmt = WaveFormatEx {
            w_format_tag: WAVE_FORMAT_PCM,
            n_channels: 2,
            n_samples_per_sec: 48_000,
            n_avg_bytes_per_sec: 48_000 * 4,
            n_block_align: 4,
            w_bits_per_sample: 16,
            cb_size: 0,
        };
        let mut hwo: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            waveOutOpen(
                &mut hwo,
                WAVE_MAPPER,
                &fmt,
                event as usize,
                0,
                CALLBACK_EVENT,
            )
        };
        if rc != 0 || hwo.is_null() {
            unsafe {
                let _ = CloseHandle(event);
            }
            return;
        }

        let hdr_sz = std::mem::size_of::<WaveHdr>() as u32;
        let mut bufs: Vec<Box<[i16]>> = (0..NUM_BLOCKS)
            .map(|_| vec![0i16; BLOCK_FRAMES * 2].into_boxed_slice())
            .collect();
        let mut hdrs: Vec<Box<WaveHdr>> = bufs
            .iter_mut()
            .map(|b| {
                Box::new(WaveHdr {
                    lp_data: b.as_mut_ptr() as *mut u8,
                    dw_buffer_length: (b.len() * std::mem::size_of::<i16>()) as u32,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: 0,
                    dw_loops: 0,
                    lp_next: std::ptr::null_mut(),
                    reserved: 0,
                })
            })
            .collect();

        // Prepare every header BEFORE writing any block so a partial prepare failure
        // cleanly unprepares & closes WinMM without leaving live pointers in the driver.
        unsafe {
            let mut prepared = 0usize;
            for h in &mut hdrs {
                let ptr: *mut WaveHdr = &mut **h;
                if waveOutPrepareHeader(hwo, ptr, hdr_sz) != 0 {
                    for prev in hdrs.iter_mut().take(prepared) {
                        let pptr: *mut WaveHdr = &mut **prev;
                        let _ = waveOutUnprepareHeader(hwo, pptr, hdr_sz);
                    }
                    let _ = waveOutClose(hwo);
                    let _ = CloseHandle(event);
                    return;
                }
                prepared += 1;
            }
            for h in &mut hdrs {
                let ptr: *mut WaveHdr = &mut **h;
                let _ = waveOutWrite(hwo, ptr, hdr_sz);
            }
        }

        // Active voice playback cursors (frame index into `click_pcm`)
        let mut voices: [Option<usize>; MAX_VOICES] = [None; MAX_VOICES];

        loop {
            unsafe {
                let _ = WaitForSingleObject(event, 100);
            }

            // Drain any pending click triggers into free voice slots
            let mut trig = PENDING_CLICKS.swap(0, Ordering::AcqRel);
            while trig > 0 {
                trig -= 1;
                if let Some(slot) = voices.iter_mut().find(|v| v.is_none()) {
                    *slot = Some(0);
                } else {
                    // All voices active -> steal the oldest (largest cursor)
                    if let Some((idx, _)) = voices
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, v)| v.unwrap_or(0))
                    {
                        voices[idx] = Some(0);
                    }
                }
            }

            let enabled = UI_SOUNDS_ENABLED.load(Ordering::Relaxed);
            for i in 0..NUM_BLOCKS {
                let is_done = unsafe { (std::ptr::read_volatile(&hdrs[i].dw_flags) & WHDR_DONE) != 0 };
                if !is_done {
                    continue;
                }
                let out = &mut bufs[i];
                let any_active = enabled && voices.iter().any(|v| v.is_some());
                if !any_active {
                    out.fill(0);
                    if !enabled {
                        voices = [None; MAX_VOICES];
                    }
                } else {
                    for f in 0..BLOCK_FRAMES {
                        let mut acc_l = 0i32;
                        let mut acc_r = 0i32;
                        for v in &mut voices {
                            if let Some(pos) = *v {
                                if pos < click_frames {
                                    acc_l += click_pcm[pos * 2] as i32;
                                    acc_r += click_pcm[pos * 2 + 1] as i32;
                                    *v = Some(pos + 1);
                                } else {
                                    *v = None;
                                }
                            }
                        }
                        out[f * 2] = acc_l.clamp(-32767, 32767) as i16;
                        out[f * 2 + 1] = acc_r.clamp(-32767, 32767) as i16;
                    }
                }
                unsafe {
                    let ptr: *mut WaveHdr = &mut *hdrs[i];
                    let _ = waveOutWrite(hwo, ptr, hdr_sz);
                }
            }
        }
    }
}
