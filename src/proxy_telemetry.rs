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
//! The proxy's attitude needs two corrections, because telemetry-parser
//! reads it as it would a clip:
//!
//! - It times a recording by its video's frame rate over the sensor's, as
//!   for slow motion. The proxy's 25 fps of the clip's 50 isn't slow motion,
//!   only every other frame, so its times come out doubled.
//! - Its times count from the proxy's own first frame, which can be a frame
//!   or a few before or after the clip's; and its readings sit 9.5 ms
//!   (`PROXY_STAMP_MS`) later than the clip's same readings.
//!
//! Measured on six clips from five days, whose first frames were 0, -20, +40
//! and +60 ms apart, the attitude so placed agrees with the clip's to
//! 0.04-0.11° on average. Only that pairing (a 50 fps clip, a 25 fps proxy)
//! is measured, so any other reads the clip. The proxy's lens calibration is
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

/// How much later the proxy's readings are stamped than the clip's same
/// readings, once both count from the same frame.
const PROXY_STAMP_MS: f64 = 9.5;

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
    let rig = telemetry_parser::util::camera_rig(&parse_clip(input, &|_| {}, true)?).context("no lens calibration in the clip")?;
    let shift_ms = (dji::first_frame_us(proxy)? as f64 - dji::first_frame_us(input)? as f64) / 1000.0 - PROXY_STAMP_MS;
    let mut f = File::open(proxy)?;
    let size = f.metadata()?.len() as usize;
    // telemetry-parser picks its reader by the file's extension and has none
    // for .LRF; by the clip's name it reads the proxy as the clip it is.
    let parsed = telemetry_parser::Input::from_stream(&mut f, size, input, progress, Arc::new(AtomicBool::new(false)))?;
    let scale = proxy_fps / clip_fps;
    let quats: Quats = imu::read(&parsed).quats.into_iter().map(|(t, q)| (t * scale + shift_ms, q)).collect();
    let (Some(first), Some(last)) = (quats.first(), quats.last()) else { bail!("no motion data in the proxy") };
    let (span, duration) = ((last.0 - first.0) / 1000.0, ffmpeg::duration(input)?);
    ensure!((span - duration).abs() < 1.0, "the proxy's motion data spans {span:.1} s of the clip's {duration:.1} s");
    Ok(Some((Some(rig), quats)))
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
}
