use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const BAR_COUNT: usize = 22;
const RING_LEN: usize = 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcAudioSpectrumPayload {
    pub bars: Vec<u8>,
    pub energy: u8,
    pub playing: bool,
}

#[derive(Clone)]
pub struct AudioMonitorState {
    active: Arc<AtomicBool>,
    wake: Arc<(Mutex<bool>, Condvar)>,
    app: Arc<OnceLock<AppHandle>>,
    started: Arc<AtomicBool>,
}

impl AudioMonitorState {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            wake: Arc::new((Mutex::new(false), Condvar::new())),
            app: Arc::new(OnceLock::new()),
            started: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn bind_and_start(&self, app: AppHandle) {
        let _ = self.app.set(app.clone());
        if self
            .started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            let active = self.active.clone();
            let wake = self.wake.clone();
            thread::Builder::new()
                .name("gateway-wasapi-loopback".to_string())
                .spawn(move || {
                    #[cfg(windows)]
                    run_wasapi_loopback_worker(app, active, wake);
                    #[cfg(not(windows))]
                    let _ = (app, active, wake);
                })
                .ok();
        }
    }

    pub fn set_active(&self, enabled: bool) {
        self.active.store(enabled, Ordering::SeqCst);
        if let Ok(mut guard) = self.wake.0.lock() {
            *guard = enabled;
            self.wake.1.notify_all();
        }
    }
}

/// Computes normalized 22-band logarithmic Goertzel magnitudes from a mono PCM window.
pub(crate) fn compute_goertzel_bands(
    samples: &[f32; RING_LEN],
    write_pos: usize,
    sample_rate: u32,
    hann: &[f32; RING_LEN],
    prev_bars: &mut [f32; BAR_COUNT],
    agc_peak: &mut f32,
) -> (Vec<u8>, u8, bool) {
    let mut sum_sq = 0.0f32;
    let mut ordered = [0.0f32; RING_LEN];
    for i in 0..RING_LEN {
        let s = samples[(write_pos + i) % RING_LEN];
        sum_sq += s * s;
        ordered[i] = s * hann[i];
    }

    let rms = (sum_sq / RING_LEN as f32).sqrt();
    let silent = rms < 0.00022;

    let sr = (sample_rate.max(8_000) as f32).min(192_000.0);
    let mut raw_bands = [0.0f32; BAR_COUNT];
    let mut frame_max = 0.0f32;

    if !silent {
        let f_min = 65.0f32;
        let f_max = (sr * 0.42).min(8_800.0).max(1_200.0);
        let ratio = f_max / f_min;

        for b in 0..BAR_COUNT {
            let freq = f_min * ratio.powf(b as f32 / (BAR_COUNT - 1) as f32);
            let omega = (2.0 * std::f32::consts::PI * freq) / sr;
            let coeff = 2.0 * omega.cos();

            let mut q1 = 0.0f32;
            let mut q2 = 0.0f32;
            for &x in &ordered {
                let q0 = coeff * q1 - q2 + x;
                q2 = q1;
                q1 = q0;
            }
            let power = (q1 * q1 + q2 * q2 - q1 * q2 * coeff).max(0.0);
            // Compensate natural spectral tilt (gentle lift on mids/highs)
            let tilt = 1.0 + (b as f32 / BAR_COUNT as f32) * 0.85;
            let mag = (power.sqrt() / (RING_LEN as f32 * 0.25)) * tilt;
            raw_bands[b] = mag;
            if mag > frame_max {
                frame_max = mag;
            }
        }
    }

    // Slow-release Automatic Gain Control so both soft tracks and punchy videos stay lively
    *agc_peak = (*agc_peak * 0.992).max(frame_max).max(0.012);

    let mut out_bars = Vec::with_capacity(BAR_COUNT);
    let mut band_sum = 0.0f32;
    let mut band_peak = 0.0f32;
    let mut any_non_zero = false;

    for b in 0..BAR_COUNT {
        let target = if silent {
            0.0
        } else {
            (raw_bands[b] / *agc_peak).powf(0.68).clamp(0.0, 1.0)
        };
        let coeff = if target > prev_bars[b] { 0.58 } else { 0.24 };
        prev_bars[b] += (target - prev_bars[b]) * coeff;
        if prev_bars[b] < 0.008 {
            prev_bars[b] = 0.0;
        }
        if prev_bars[b] > band_peak {
            band_peak = prev_bars[b];
        }
        let val = (prev_bars[b] * 100.0).round().clamp(0.0, 100.0) as u8;
        if val > 0 {
            any_non_zero = true;
        }
        band_sum += prev_bars[b];
        out_bars.push(val);
    }

    let band_mean = band_sum / BAR_COUNT as f32;
    let energy = ((band_peak * 0.58 + band_mean * 0.42) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    let playing = !silent && (energy > 1 || any_non_zero);
    (out_bars, energy, playing || any_non_zero)
}

#[cfg(windows)]
fn run_wasapi_loopback_worker(
    app: AppHandle,
    active: Arc<AtomicBool>,
    wake: Arc<(Mutex<bool>, Condvar)>,
) {
    use std::ptr::slice_from_raw_parts;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::Media::KernelStreaming::{
        KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE,
    };
    use windows::Win32::Media::Multimedia::{
        KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    const WAVE_FORMAT_PCM_TAG: u16 = 1;

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct MixFmtGuard(*mut WAVEFORMATEX);
    impl Drop for MixFmtGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CoTaskMemFree(Some(self.0 as _)) };
            }
        }
    }

    let com_hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _com_guard = ComGuard(com_hr.is_ok());

    let mut hann = [0.0f32; RING_LEN];
    for i in 0..RING_LEN {
        hann[i] =
            0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (RING_LEN - 1) as f32).cos());
    }

    loop {
        if !active.load(Ordering::Acquire) {
            if let Ok(mut guard) = wake.0.lock() {
                while !*guard {
                    match wake.1.wait(guard) {
                        Ok(g) => guard = g,
                        Err(e) => guard = e.into_inner(),
                    }
                }
            }
        }

        if !active.load(Ordering::Acquire) {
            continue;
        }

        // Open default eRender device strictly in playback LOOPBACK mode (zero microphone access)
        let setup: windows::core::Result<(IAudioClient, IAudioCaptureClient, u32, u16, u16, bool)> =
            (|| -> windows::core::Result<_> {
                unsafe {
                    let enumerator: IMMDeviceEnumerator =
                        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
                    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                    let pwfx = client.GetMixFormat()?;
                    let _fmt_guard = MixFmtGuard(pwfx);
                    let wf = &*pwfx;
                    let sample_rate = wf.nSamplesPerSec;
                    let channels = wf.nChannels.max(1);
                    let bits = wf.wBitsPerSample;

                    let is_float = if wf.wFormatTag == WAVE_FORMAT_IEEE_FLOAT as u16 {
                        true
                    } else if wf.wFormatTag == WAVE_FORMAT_EXTENSIBLE as u16 {
                        let ext = &*(pwfx as *const WAVEFORMATEXTENSIBLE);
                        let sub = ext.SubFormat;
                        sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
                    } else if wf.wFormatTag == WAVE_FORMAT_PCM_TAG {
                        false
                    } else {
                        let ext = &*(pwfx as *const WAVEFORMATEXTENSIBLE);
                        let sub = ext.SubFormat;
                        sub != KSDATAFORMAT_SUBTYPE_PCM && bits == 32
                    };

                    // 80 ms shared-mode loopback buffer in 100ns units
                    client.Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_LOOPBACK,
                        800_000,
                        0,
                        pwfx,
                        None,
                    )?;
                    let capture: IAudioCaptureClient = client.GetService()?;
                    client.Start()?;
                    Ok((client, capture, sample_rate, channels, bits, is_float))
                }
            })();

        let Ok((client, capture, sample_rate, channels, bits, is_float)) = setup else {
            thread::sleep(Duration::from_millis(800));
            continue;
        };

        let mut ring = [0.0f32; RING_LEN];
        let mut write_pos = 0usize;
        let mut prev_bars = [0.0f32; BAR_COUNT];
        let mut agc_peak = 0.04f32;
        let mut sent_idle = false;
        let mut silent_ticks = 0u32;

        while active.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(32));

            let mut got_audio_this_tick = false;
            let mut fatal_err = false;

            loop {
                let next_frames = unsafe { capture.GetNextPacketSize() };
                let Ok(pkt_frames) = next_frames else {
                    fatal_err = true;
                    break;
                };
                if pkt_frames == 0 {
                    break;
                }

                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;

                let hr = unsafe {
                    capture.GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                };
                if hr.is_err() {
                    fatal_err = true;
                    break;
                }

                let is_silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0;
                if is_silent || data_ptr.is_null() || num_frames == 0 {
                    for _ in 0..(num_frames as usize).min(RING_LEN) {
                        ring[write_pos] = 0.0;
                        write_pos = (write_pos + 1) % RING_LEN;
                    }
                } else {
                    got_audio_this_tick = true;
                    let ch = channels as usize;
                    let frames = num_frames as usize;

                    if is_float && bits == 32 {
                        let floats = unsafe {
                            &*slice_from_raw_parts(data_ptr as *const f32, frames * ch)
                        };
                        for f in 0..frames {
                            let mut mono = 0.0f32;
                            let base = f * ch;
                            for c in 0..ch {
                                mono += floats[base + c];
                            }
                            ring[write_pos] = mono / ch as f32;
                            write_pos = (write_pos + 1) % RING_LEN;
                        }
                    } else if !is_float && bits == 16 {
                        let pcm = unsafe {
                            &*slice_from_raw_parts(data_ptr as *const i16, frames * ch)
                        };
                        for f in 0..frames {
                            let mut mono = 0.0f32;
                            let base = f * ch;
                            for c in 0..ch {
                                mono += pcm[base + c] as f32 / 32768.0;
                            }
                            ring[write_pos] = mono / ch as f32;
                            write_pos = (write_pos + 1) % RING_LEN;
                        }
                    } else if !is_float && bits == 32 {
                        let pcm = unsafe {
                            &*slice_from_raw_parts(data_ptr as *const i32, frames * ch)
                        };
                        for f in 0..frames {
                            let mut mono = 0.0f32;
                            let base = f * ch;
                            for c in 0..ch {
                                mono += pcm[base + c] as f32 / 2_147_483_648.0;
                            }
                            ring[write_pos] = mono / ch as f32;
                            write_pos = (write_pos + 1) % RING_LEN;
                        }
                    }
                }

                let _ = unsafe { capture.ReleaseBuffer(num_frames) };
            }

            if fatal_err {
                break;
            }

            if !got_audio_this_tick {
                silent_ticks = silent_ticks.saturating_add(1);
                if silent_ticks >= 4 {
                    for _ in 0..192 {
                        ring[write_pos] = 0.0;
                        write_pos = (write_pos + 1) % RING_LEN;
                    }
                }
            } else {
                silent_ticks = 0;
            }

            let (bars, energy, alive) = compute_goertzel_bands(
                &ring,
                write_pos,
                sample_rate,
                &hann,
                &mut prev_bars,
                &mut agc_peak,
            );

            if alive || !sent_idle {
                sent_idle = !alive;
                let _ = app.emit(
                    "gateway://pc-audio-spectrum",
                    PcAudioSpectrumPayload {
                        bars,
                        energy,
                        playing: alive && energy > 1,
                    },
                );
            }
        }

        let _ = unsafe { client.Stop() };
        if !active.load(Ordering::Acquire) {
            let _ = app.emit(
                "gateway://pc-audio-spectrum",
                PcAudioSpectrumPayload {
                    bars: vec![0; BAR_COUNT],
                    energy: 0,
                    playing: false,
                },
            );
        } else {
            thread::sleep(Duration::from_millis(600));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_440hz_tone_peak_in_middle_bands() {
        let mut ring = [0.0f32; RING_LEN];
        let mut hann = [0.0f32; RING_LEN];
        let sr = 48_000u32;
        for i in 0..RING_LEN {
            hann[i] =
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (RING_LEN - 1) as f32).cos());
            ring[i] = (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / sr as f32).sin() * 0.4;
        }
        let mut prev = [0.0f32; BAR_COUNT];
        let mut agc = 0.05f32;
        let (bars, energy, alive) =
            compute_goertzel_bands(&ring, 0, sr, &hann, &mut prev, &mut agc);
        assert!(alive);
        assert!(energy > 5);
        assert_eq!(bars.len(), BAR_COUNT);
        let max_val = *bars.iter().max().unwrap_or(&0);
        assert!(max_val >= 35, "Expected clear peak near 440Hz, got {bars:?}");
    }
}
