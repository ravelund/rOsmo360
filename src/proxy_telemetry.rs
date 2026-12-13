//! A clip's lens calibration and attitude in seconds rather than minutes.
//!
//! Loading a clip from a USB hard disk took minutes, for two reasons, each
//! about as slow as the other on a 13-minute clip (17 GB):
//!
//! - The Osmo 360 writes a box of its own (`camd`, about 50 MB on a long
//!   clip) after the index (`moov`). telemetry-parser looks for the index in
//!   the last 40 MB, misses it, and then reads all of the clip's gigabytes
//!   to find it: 139 s. Handing it the file as if it ended with the index
//!   (`Head`) puts the index back where it looks.
//! - The attitude is a few hundred bytes a frame, spread over the gigabytes:
//!   one seek each, 41 s for a 4.8 GB clip. The proxy (.LRF) beside the clip
//!   carries the same attitude, at 500 Hz to the clip's 1 kHz, in a file a
//!   twentieth the size: 2 s.
//!
//! The proxy carries every other frame's metadata packet, each with that
//! frame's own readings (20 ms of them at 1 kHz), and telemetry-parser reads
//! it as it would a clip, which takes three corrections:
//!
//! - It times a recording by its video's frame rate over the sensor's, as
//!   for slow motion. The proxy's 25 fps of the clip's 50 isn't slow motion,
//!   only every other frame, so its times come out doubled.
//! - It spaces the readings by a line fitted through the packets' stamps,
//!   taking them to follow one another without a break, so a packet's 20 ms
//!   are spread over the 40 ms to the next. Left so, the readings ran up to
//!   7 ms early or late in a sawtooth a proxy frame long, and a stabilised
//!   picture wobbled twice as much as from the clip (0049, a 50 fps clip
//!   swung at up to 400°/s: 0.43° a frame against 0.23°). Each packet's
//!   readings are drawn back together from its first.
//! - Its times count from the proxy's own first frame, which can be a frame
//!   or a few before or after the clip's.
//!
//! The proxy's first packet is the clip's second frame's, and the modes that
//! hold the starting orientation take it from the first reading, so the
//! clip's first packet (read for the calibration anyway) goes in front.
//!
//! So placed, the proxy's readings are the clip's own, at their times to
//! 0.3 ms; between packets (20 ms) they are interpolated. On 0049 the
//! attitude agrees with the clip's to 0.02° on average, and a stabilised
//! render to 0.02° a frame. Only that pairing (a 50 fps clip, a 25 fps
//! proxy) is measured, so any other reads the clip. The proxy's lens calibration is
//! made for its own picture (scaled to its size, its readout timed as slow
//! motion), so the calibration still comes from the clip: its first metadata
//! sample, one seek.

use crate::{dji, ffmpeg, imu};
use anyhow::{Context, Result, bail, ensure};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, atomic::AtomicBool};
use telemetry_parser::rig::CameraRig;

/// The attitude series: (ms, quaternion w x y z).
pub type Quats = Vec<(f64, [f64; 4])>;

/// `input`'s lens calibration and attitude: the attitude from its proxy when
/// it has one that can stand in for it, else from the clip itself.
pub fn load(input: &Path, progress: &dyn Fn(f64)) -> Result<(Option<CameraRig>, Quats)> {
    if let Some(proxy) = ffmpeg::proxy(input) {
        match from_proxy(input, &proxy, progress) {
            Ok(Some(motion)) => return Ok(motion),
            Ok(None) => {}
            Err(e) => eprintln!("reading the motion data from the clip itself, not its proxy: {e:#}"),
        }
    }
    let parsed = parse_clip(input, progress, false)?;
    Ok((telemetry_parser::util::camera_rig(&parsed), imu::read(&parsed).quats))
}

/// telemetry-parser's reading of the clip itself, through `Head`;
/// `probe_only` stops at the first metadata sample.
pub fn parse_clip(input: &Path, progress: &dyn Fn(f64), probe_only: bool) -> Result<telemetry_parser::Input> {
    let mut head = Head::open(input)?;
    let len = head.len as usize;
    let options = telemetry_parser::InputOptions { probe_only, ..Default::default() };
    let cancel = Arc::new(AtomicBool::new(false));
    Ok(telemetry_parser::Input::from_stream_with_options(&mut head, len, input, progress, cancel, options)?)
}

/// The proxy's attitude, or `None`, quietly, for a pairing whose timing
/// wasn't measured (every clip but a 50 fps one with a 25 fps proxy: most
/// people's, which would otherwise be told so at every load).
fn from_proxy(input: &Path, proxy: &Path, progress: &dyn Fn(f64)) -> Result<Option<(Option<CameraRig>, Quats)>> {
    let (clip_fps, proxy_fps) = (ffmpeg::frame_rate(input)?, ffmpeg::frame_rate(proxy)?);
    if (clip_fps - 50.0).abs() >= 0.01 || (proxy_fps - 25.0).abs() >= 0.01 {
        return Ok(None);
    }
    let first_packet = parse_clip(input, &|_| {}, true)?;
    let rig = telemetry_parser::util::camera_rig(&first_packet).context("no lens calibration in the clip")?;
    let shift_ms = (dji::first_frame_us(proxy)? as f64 - dji::first_frame_us(input)? as f64) / 1000.0;
    let mut f = File::open(proxy)?;
    let size = f.metadata()?.len() as usize;
    // telemetry-parser picks its reader by the file's extension and has none
    // for .LRF; by the clip's name it reads the proxy as the clip it is.
    let parsed = telemetry_parser::Input::from_stream(&mut f, size, input, progress, Arc::new(AtomicBool::new(false)))?;
    let proxy = retime(imu::packets(&parsed), proxy_fps / clip_fps, shift_ms);
    let from = proxy.first().map_or(f64::INFINITY, |r| r.0);
    let mut quats: Quats = imu::packets(&first_packet).into_iter().flatten().filter(|r| r.0 < from).collect();
    quats.extend(proxy);
    let (Some(first), Some(last)) = (quats.first(), quats.last()) else { bail!("no motion data in the proxy") };
    let (span, duration) = ((last.0 - first.0) / 1000.0, ffmpeg::duration(input)?);
    ensure!((span - duration).abs() < 1.0, "the proxy's motion data spans {span:.1} s of the clip's {duration:.1} s");
    Ok(Some((Some(rig), quats)))
}

/// The proxy's packets of readings on the clip's clock. telemetry-parser
/// spaced each packet's readings `1 / scale` too far apart and then timed
/// the whole series `1 / scale` times too slow; `shift_ms` is where the
/// proxy's first frame falls in the clip.
fn retime(packets: Vec<Quats>, scale: f64, shift_ms: f64) -> Quats {
    packets
        .into_iter()
        .flat_map(|packet| {
            let first = packet.first().map_or(0.0, |r| r.0);
            packet.into_iter().map(move |(t, q)| ((first + (t - first) * scale) * scale + shift_ms, q))
        })
        .collect()
}

/// A clip read as if it ended with its index (`moov`): what follows it is
/// left out.
struct Head {
    file: File,
    len: u64,
    pos: u64,
}

impl Head {
    fn open(input: &Path) -> Result<Self> {
        let mut file = File::open(input).with_context(|| format!("opening {}", input.display()))?;
        let len = index_end(&mut file).unwrap_or(file.metadata()?.len());
        file.seek(SeekFrom::Start(0))?;
        Ok(Head { file, len, pos: 0 })
    }
}

/// Where the top-level `moov` box ends, from the boxes' headers alone.
fn index_end(f: &mut File) -> Result<u64> {
    let size = f.metadata()?.len();
    let mut pos = 0;
    while pos + 8 <= size {
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let len = match u32::from_be_bytes(h[..4].try_into().unwrap()) {
            0 => size - pos,
            1 => {
                let mut large = [0u8; 8];
                f.read_exact(&mut large)?;
                u64::from_be_bytes(large)
            }
            n => n as u64,
        };
        ensure!(len >= 8, "a box {len} bytes long at {pos}");
        if &h[4..] == b"moov" {
            return Ok(pos + len);
        }
        pos += len;
    }
    bail!("no moov box")
}

impl Read for Head {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.len.saturating_sub(self.pos).min(buf.len() as u64) as usize;
        let n = self.file.read(&mut buf[..left])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for Head {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
        };
        if at < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before the start"));
        }
        self.pos = at as u64;
        self.file.seek(SeekFrom::Start(self.pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ftyp, mdat, moov, then a box of the camera's own: the index ends after
    /// moov, and reads and seeks from the end stop there.
    #[test]
    fn head_ends_with_the_index() {
        let path = std::env::temp_dir().join(format!("rosmo360-head-{}.mp4", std::process::id()));
        let boxed = |kind: &[u8; 4], body: usize| [&((body + 8) as u32).to_be_bytes()[..], kind, &vec![7u8; body]].concat();
        // mdat in the 64-bit form, as the OSV writes it.
        let mdat = [&1u32.to_be_bytes()[..], b"mdat", &(16u64 + 100).to_be_bytes(), &[0u8; 100]].concat();
        let file = [boxed(b"ftyp", 12), mdat, boxed(b"moov", 40), boxed(b"camd", 500)].concat();
        std::fs::write(&path, &file).unwrap();
        let mut head = Head::open(&path).unwrap();
        let end = 20 + 116 + 48;
        assert_eq!(head.len, end as u64);
        head.seek(SeekFrom::End(-8)).unwrap();
        let mut rest = Vec::new();
        head.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, file[end - 8..end]);
        std::fs::remove_file(&path).unwrap();
    }

    /// Every other 20 ms frame's packet, as telemetry-parser times a 25 fps
    /// proxy of a 50 fps clip: the packets 80 ms apart, their 20 readings
    /// 4 ms apart. On the clip's clock they're 40 ms apart, 1 ms apart
    /// within, from the shift on.
    #[test]
    fn proxy_packets_go_back_to_their_frames() {
        let q = [1.0, 0.0, 0.0, 0.0];
        let packets = (0..3).map(|p| (0..20).map(|i| (p as f64 * 80.0 + i as f64 * 4.0, q)).collect()).collect();
        let times: Vec<f64> = retime(packets, 0.5, 20.0).iter().map(|r| r.0).collect();
        let want: Vec<f64> = (0..3).flat_map(|p| (0..20).map(move |i| 20.0 + p as f64 * 40.0 + i as f64)).collect();
        assert_eq!(times, want);
    }
}
