//! On-demand WASAPI loopback audio spectrum telemetry (`audio.fft`) with a pure-Rust
//! radix-2 Cooley-Tukey FFT (zero background threads when widgets aren't subscribed).

use std::f32::consts::PI;
use std::ptr::null_mut;
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};

struct CoTaskMemGuard(*mut u8);

impl Drop for CoTaskMemGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Allocated by COM `IAudioClient::GetMixFormat`.
            unsafe {
                CoTaskMemFree(Some(self.0.cast()));
            }
        }
    }
}

struct AudioClientStopGuard<'a>(&'a IAudioClient);

impl Drop for AudioClientStopGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: Valid started `IAudioClient`.
        unsafe {
            let _ = self.0.Stop();
        }
    }
}

/// Computes `num_bands` normalized (`0.0..=1.0`) log-spaced magnitude bands from mono PCM samples
/// using a Hann window and pure-Rust radix-2 Cooley-Tukey FFT.
pub fn compute_fft_bands(samples: &[f32], num_bands: usize) -> Vec<f32> {
    let n = 512usize;
    let num_bands = num_bands.max(1);
    if samples.is_empty() {
        return vec![0.0; num_bands];
    }

    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    let start = samples.len().saturating_sub(n);
    let len = samples.len() - start;
    for (i, &s) in samples[start..].iter().enumerate() {
        let w = if len > 1 {
            0.5 * (1.0 - ((2.0 * PI * i as f32) / (len - 1) as f32).cos())
        } else {
            1.0
        };
        re[i] = s * w;
    }

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Cooley-Tukey decimation-in-time butterflies.
    let mut step = 2usize;
    while step <= n {
        let half = step / 2;
        let angle = -2.0 * PI / (step as f32);
        let (w_sin, w_cos) = angle.sin_cos();
        for start_idx in (0..n).step_by(step) {
            let (mut ur, mut ui) = (1.0f32, 0.0f32);
            for k in 0..half {
                let even = start_idx + k;
                let odd = even + half;
                let tr = ur * re[odd] - ui * im[odd];
                let ti = ur * im[odd] + ui * re[odd];
                re[odd] = re[even] - tr;
                im[odd] = im[even] - ti;
                re[even] += tr;
                im[even] += ti;
                let next_ur = ur * w_cos - ui * w_sin;
                ui = ur * w_sin + ui * w_cos;
                ur = next_ur;
            }
        }
        step <<= 1;
    }

    let half_bins = n / 2;
    let mut mags = Vec::with_capacity(half_bins);
    let norm = 2.0 / (n as f32);
    for i in 1..half_bins {
        let mag = (re[i] * re[i] + im[i] * im[i]).sqrt() * norm;
        mags.push(mag);
    }

    // Aggregate FFT bins into `num_bands` logarithmic frequency bands.
    let max_bin = mags.len().max(1) as f32;
    let mut bands = vec![0.0f32; num_bands];
    for (b, slot) in bands.iter_mut().enumerate() {
        let f0 = (max_bin).powf(b as f32 / num_bands as f32).floor() as usize;
        let f1 = (max_bin).powf((b + 1) as f32 / num_bands as f32).ceil() as usize;
        let lo = f0.min(mags.len().saturating_sub(1));
        let hi = f1.max(lo + 1).min(mags.len());
        let peak = mags[lo..hi].iter().copied().fold(0.0f32, f32::max);
        // Gentle logarithmic perceptual curve mapped to 0.0..=1.0.
        let shaped = (1.0 + peak * 24.0).ln() / (1.0f32 + 24.0).ln();
        *slot = ((shaped.clamp(0.0, 1.0)) * 1000.0).round() / 1000.0;
    }
    bands
}

/// Captures a short WASAPI loopback snapshot (~22 ms) on the default render endpoint and computes
/// 16 log-spaced spectrum bands (`audio.fft`). Returns `{ active: false, ... }` cleanly when silent.
pub fn read_audio_fft() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    match capture_loopback_fft() {
        Ok(data) => TopicEnvelope {
            topic: "audio.fft".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "audio.fft".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: json!({
                "active": false,
                "peak": 0.0,
                "rms": 0.0,
                "bands": vec![0.0; 16],
            }),
            error: Some(err),
        },
    }
}

fn capture_loopback_fft() -> Result<Value, String> {
    // SAFETY: Standard Win32 WASAPI shared loopback capture with RAII cleanup guards.
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            hr.ok().map_err(|e| e.to_string())?;
        }

        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioClient failed: {e}"))?;

        let wf_ptr: *mut WAVEFORMATEX = client
            .GetMixFormat()
            .map_err(|e| format!("GetMixFormat failed: {e}"))?;
        let _wf_guard = CoTaskMemGuard(wf_ptr.cast());
        if wf_ptr.is_null() {
            return Err("GetMixFormat returned null".into());
        }
        let wf = &*wf_ptr;
        let channels = wf.nChannels.max(1) as usize;
        let sample_rate = wf.nSamplesPerSec;
        let bits = wf.wBitsPerSample;
        let fmt_tag = wf.wFormatTag;
        let is_float = if fmt_tag == 3 {
            true
        } else if fmt_tag == 0xFFFE && wf.cbSize >= 22 {
            // In WAVEFORMATEXTENSIBLE, SubFormat GUID starts at offset sizeof(WAVEFORMATEX) + 6.
            let base = wf_ptr.cast::<u8>().add(std::mem::size_of::<WAVEFORMATEX>() + 6);
            let sub_data1 = std::ptr::read_unaligned(base.cast::<u32>());
            sub_data1 == 3
        } else {
            false
        };

        // 50 ms buffer in 100ns units = 500_000.
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                500_000,
                0,
                wf_ptr,
                None,
            )
            .map_err(|e| format!("IAudioClient::Initialize failed: {e}"))?;
        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| format!("GetService IAudioCaptureClient failed: {e}"))?;

        client
            .Start()
            .map_err(|e| format!("IAudioClient::Start failed: {e}"))?;
        let _stop_guard = AudioClientStopGuard(&client);

        std::thread::sleep(std::time::Duration::from_millis(22));

        let mut mono = Vec::<f32>::with_capacity(1024);
        let mut hops = 0u32;
        while hops < 32 {
            hops += 1;
            let packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            if packet_frames == 0 {
                break;
            }
            let mut data_ptr: *mut u8 = null_mut();
            let mut frames_read = 0u32;
            let mut flags = 0u32;
            if capture
                .GetBuffer(&mut data_ptr, &mut frames_read, &mut flags, None, None)
                .is_err()
            {
                break;
            }

            let silent = (flags & 0x2) != 0 || data_ptr.is_null();
            if silent {
                mono.extend(std::iter::repeat_n(0.0f32, frames_read as usize));
            } else if is_float && bits == 32 {
                let slice = std::slice::from_raw_parts(
                    data_ptr.cast::<f32>(),
                    (frames_read as usize) * channels,
                );
                for frame in slice.chunks_exact(channels) {
                    let avg: f32 = frame.iter().sum::<f32>() / (channels as f32);
                    mono.push(avg);
                }
            } else if bits == 16 {
                let slice = std::slice::from_raw_parts(
                    data_ptr.cast::<i16>(),
                    (frames_read as usize) * channels,
                );
                for frame in slice.chunks_exact(channels) {
                    let avg: f32 =
                        frame.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / (channels as f32);
                    mono.push(avg);
                }
            }

            let _ = capture.ReleaseBuffer(frames_read);
        }

        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f32;
        for &s in &mono {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += s * s;
        }
        let rms = if mono.is_empty() {
            0.0
        } else {
            (sum_sq / mono.len() as f32).sqrt()
        };
        let active = peak > 0.0005;
        let bands = if active {
            compute_fft_bands(&mono, 16)
        } else {
            vec![0.0; 16]
        };

        Ok(json!({
            "active": active,
            "peak": (peak * 1000.0).round() / 1000.0,
            "rms": (rms * 1000.0).round() / 1000.0,
            "bands": bands,
            "sampleRate": sample_rate,
            "frames": mono.len(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_fft_bands_isolates_low_and_high_tones() {
        let sample_rate = 48000.0f32;
        let low_tone: Vec<f32> = (0..512)
            .map(|i| (2.0 * PI * 300.0 * (i as f32) / sample_rate).sin())
            .collect();
        let high_tone: Vec<f32> = (0..512)
            .map(|i| (2.0 * PI * 14000.0 * (i as f32) / sample_rate).sin())
            .collect();

        let low_bands = compute_fft_bands(&low_tone, 16);
        let high_bands = compute_fft_bands(&high_tone, 16);
        assert_eq!(low_bands.len(), 16);
        assert_eq!(high_bands.len(), 16);

        let low_peak_idx = low_bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap()
            .0;
        let high_peak_idx = high_bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap()
            .0;

        assert!(
            high_peak_idx > low_peak_idx,
            "expected higher frequency tone to peak in a higher band: low={low_peak_idx}, high={high_peak_idx}"
        );
    }

    #[test]
    fn read_audio_fft_never_panics_and_returns_valid_envelope() {
        let env = read_audio_fft();
        assert_eq!(env.topic, "audio.fft");
        assert_eq!(env.data["bands"].as_array().map(|a| a.len()), Some(16));
    }
}
