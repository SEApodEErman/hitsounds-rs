//! Waveform overview data for the timeline.

use crate::AudioBuffer;

/// Min/max of every `bucket_ms` slice, across channels, as signed bytes:
/// `[min0, max0, min1, max1, ...]`. Small enough to send to the UI in one piece
/// (a four-minute song at 2 ms is about 240 kB).
pub fn peaks(buf: &AudioBuffer, bucket_ms: f64) -> Vec<i8> {
    let channels = buf.channels.max(1) as usize;
    let frames = buf.frames();
    let per_bucket = (f64::from(buf.sample_rate) * bucket_ms / 1000.0).max(1.0);
    let buckets = (frames as f64 / per_bucket).ceil() as usize;
    let mut out = Vec::with_capacity(buckets * 2);
    for b in 0..buckets {
        let start = ((b as f64 * per_bucket) as usize).min(frames);
        let end = (((b + 1) as f64 * per_bucket) as usize)
            .max(start + 1)
            .min(frames);
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for s in &buf.samples[start * channels..end * channels] {
            lo = lo.min(*s);
            hi = hi.max(*s);
        }
        out.push((lo.clamp(-1.0, 0.0) * 127.0).round() as i8);
        out.push((hi.clamp(0.0, 1.0) * 127.0).round() as i8);
    }
    out
}

/// Min/max across channels of `buckets` equal slices of `buf`, unclamped, for a
/// sample's waveform where values past ±1.0 show clipping (D-203). Empty for an empty
/// buffer or no buckets; a buffer shorter than `buckets` repeats frames.
pub fn float_peaks(buf: &AudioBuffer, buckets: usize) -> Vec<(f32, f32)> {
    let channels = buf.channels.max(1) as usize;
    let frames = buf.frames();
    if frames == 0 || buckets == 0 {
        return Vec::new();
    }
    let boundary = |b: usize| (b as u64 * frames as u64 / buckets as u64) as usize;
    (0..buckets)
        .map(|b| {
            let start = boundary(b).min(frames - 1);
            let end = boundary(b + 1).clamp(start + 1, frames);
            buf.samples[start * channels..end * channels]
                .iter()
                .filter(|s| s.is_finite())
                .fold((0.0f32, 0.0f32), |(lo, hi), &s| (lo.min(s), hi.max(s)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_peaks_keep_values_past_full_scale() {
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 2,
            samples: vec![0.5, -1.5, 0.2, 0.1, 1.25, -0.25, 0.0, 0.0],
        };
        assert_eq!(float_peaks(&buf, 2), vec![(-1.5, 0.5), (-0.25, 1.25)]);
        // More buckets than frames: each bucket still holds a frame.
        let p = float_peaks(&buf, 8);
        assert_eq!(p.len(), 8);
        assert_eq!(p[0], (-1.5, 0.5));
        assert_eq!(p[7], (0.0, 0.0));
        assert!(float_peaks(&buf, 0).is_empty());
        assert!(float_peaks(&AudioBuffer::silent(1000, 1, 0), 10).is_empty());
    }

    #[test]
    fn one_min_max_pair_per_bucket() {
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.5, -1.0, 0.0, 0.25, 1.0],
        };
        assert_eq!(peaks(&buf, 2.0), vec![-127, 64, 0, 32, 0, 127]);
    }
}
