//! Colour effects on the framed picture: exposure, white balance, tone,
//! saturation, a vignette, opacity, sharpness and noise reduction, keyframed
//! per cut, plus the edit's fades from and to black.
//!
//! They act on the stitched view, after framing, so the player and both
//! export paths grade the same picture and a crossfade blends two graded
//! cuts. The shader's `grade` mirrors `Grade::apply`; change them together.
//! Exposure and white balance work on light (the display values decoded
//! with a 2.2 gamma), the rest on the display values themselves, as a
//! colourist's controls feel.

use crate::view::Ease;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// The effects' values; the default (all 0, opacity 1) is the picture
/// untouched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grade {
    /// Stops, −3..3.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub exposure: f64,
    /// −1..1, each a stop of contrast around mid-grey.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub contrast: f64,
    /// −1..1: pull back or lift the bright and the dark parts.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub highlights: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub shadows: f64,
    /// −1..1: cooler to warmer, and green to magenta.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub temperature: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tint: f64,
    /// −1..1: −1 is black and white, 1 double.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub saturation: f64,
    /// −1..1: like saturation, but mostly on dull colours.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vibrance: f64,
    /// 0..1: how dark the corners go.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vignette: f64,
    /// 0..1: how much of the picture shows. On the main track what's left
    /// is black, as in a fade; an overlay will show what's beneath.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// 0..1: how much of the cut's LUT (`Cut::lut`), applied before the
    /// rest; keyframed with them, so a LUT can fade in or out in a cut.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub lut: f64,
    /// 0..1: how much fine detail is lifted, before the LUT and the rest
    /// (`Detail`). Cuts only: an overlay is drawn as it is.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sharpness: f64,
    /// 0..1: how much noise is evened out, before the sharpening.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub denoise: f64,
    /// 0..1: how far faded to black, from the edit's fades; not keyframed.
    #[serde(skip)]
    pub black: f64,
}

impl Default for Grade {
    fn default() -> Self {
        Grade::from_values(NEUTRAL)
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn one() -> f64 {
    1.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

/// `Grade::values` of the picture untouched.
pub const NEUTRAL: [f64; 13] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0];

/// Stops of colour per unit of temperature or tint: at ±1, red and blue
/// are four times apart, enough to neutralise shade or low sun.
const WB_STOPS: f64 = 1.0;

impl Grade {
    pub fn is_neutral(&self) -> bool {
        *self == Grade::default()
    }

    /// The fields as a list, for blending and the panel.
    pub fn values(&self) -> [f64; 13] {
        [self.exposure, self.contrast, self.highlights, self.shadows, self.temperature, self.tint, self.saturation, self.vibrance, self.vignette, self.opacity, self.lut, self.sharpness, self.denoise]
    }

    pub fn from_values(v: [f64; 13]) -> Grade {
        let [exposure, contrast, highlights, shadows, temperature, tint, saturation, vibrance, vignette, opacity, lut, sharpness, denoise] = v;
        Grade { exposure, contrast, highlights, shadows, temperature, tint, saturation, vibrance, vignette, opacity, lut, sharpness, denoise, black: 0.0 }
    }

    /// Grades display-encoded `rgb` (0..1) at screen point `at` (−1..1 each
    /// way) of a picture `aspect` wide to its height.
    pub fn apply(&self, rgb: [f64; 3], at: [f64; 2], aspect: f64) -> [f64; 3] {
        // Light: exposure and white balance.
        let gain = 2f64.powf(self.exposure);
        let wb = [2f64.powf(WB_STOPS * self.temperature), 2f64.powf(-WB_STOPS * self.tint), 2f64.powf(-WB_STOPS * self.temperature)];
        let mut c = [0.0; 3];
        for i in 0..3 {
            c[i] = shoulder(rgb[i].max(0.0).powf(2.2) * gain * wb[i], gain * wb[i]).powf(1.0 / 2.2);
        }
        // Tone: highlights and shadows move the brightness, keeping the hue.
        // Shadows works on a bump that is 0 at black (black stays black)
        // and greatest at 0.2. The colour grows only by the square root of
        // the brightness gain: multiplied by the whole gain (6× for a pixel
        // lifted from 5% to 30%), shadows' slight warm cast turned the rock
        // in them red (user, 2026-10-14; a shadowed rock face at +0.8: its
        // colour spread 0.075 against 0.043 now, from 0.027).
        let l = luma(c);
        let smooth = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let x = (l / 0.6).clamp(0.0, 1.0);
        let lift = 0.25 * (self.shadows * 6.75 * x * (1.0 - x).powi(2) + self.highlights * smooth(0.4, 1.0, l));
        if l > 1e-4 {
            let to = (l + lift).max(0.0);
            let g = (to / l).sqrt();
            c = c.map(|v| to + (v - l) * g);
        } else {
            c = c.map(|v| (v + lift).max(0.0));
        }
        let k = 2f64.powf(self.contrast);
        c = c.map(|v| (v - 0.5) * k + 0.5);
        // Colour: saturation, and vibrance most on what's least saturated.
        let l = luma(c);
        let spread = c.iter().fold(f64::MIN, |a, &v| a.max(v)) - c.iter().fold(f64::MAX, |a, &v| a.min(v));
        let s = (1.0 + self.saturation) * (1.0 + self.vibrance * (1.0 - spread.clamp(0.0, 1.0)));
        c = c.map(|v| l + (v - l) * s);
        // The vignette, by distance from the centre (1 at the corners), the
        // opacity over black and the fade to black.
        let r = ((at[0] * aspect).powi(2) + at[1].powi(2)).sqrt() / (aspect * aspect + 1.0).sqrt();
        let keep = (1.0 - self.vignette * smooth(0.3, 1.0, r)) * self.opacity * (1.0 - self.black);
        c.map(|v| (v * keep).clamp(0.0, 1.0))
    }

    /// For the shader: (exposure gain, temperature and tint in stops,
    /// contrast gain),
    /// (highlights, shadows, saturation, vibrance), (vignette, black, 1 if
    /// it does anything, opacity).
    pub fn uniforms(&self) -> [[f32; 4]; 3] {
        let f = |v: f64| v as f32;
        [
            [f(2f64.powf(self.exposure)), f(WB_STOPS * self.temperature), f(WB_STOPS * self.tint), f(2f64.powf(self.contrast))],
            [f(self.highlights), f(self.shadows), f(self.saturation), f(self.vibrance)],
            [f(self.vignette), f(self.black), if self.is_neutral() { 0.0 } else { 1.0 }, f(self.opacity)],
        ]
    }
}

/// Noise reduction and sharpening, from the pixels around each. They work
/// on the picture as framed, before the LUT. The shader's `detailed`
/// mirrors `Detail::pixel`; change them together.
///
/// Noise reduction averages a pixel with the sixteen of `RING` that look
/// like it, its brightness and its colour each on their own: colour noise
/// is coarser and bears more of it. What differs more than noise does (an
/// edge) hardly counts, so it stays. Sharpening then lifts the pixel's
/// brightness away from the mean of the nearest four, the same on R, G and
/// B, so edges gain no colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    pub sharpen: f64,
    pub denoise: f64,
    /// How far away the nearest four are, in pixels of the view.
    pub radius: f64,
}

/// Where the pixels compared are, in radii: the four sharpening uses, then
/// the rest, spread so that coarse grain (a scaled-up video's covers
/// several pixels) is averaged too.
const RING: [[f64; 2]; 16] = [
    [-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0],
    [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0],
    [-2.0, -1.0], [1.0, -2.0], [2.0, 1.0], [-1.0, 2.0],
    [-2.5, 1.0], [-1.0, -2.5], [2.5, -1.0], [1.0, 2.5],
];

/// At full noise reduction, how different in brightness and in colour a
/// pixel may be and still count for much (the bell curve's width).
const NOISE_LUMA: f64 = 0.05;
const NOISE_COLOUR: f64 = 0.1;

/// How finely what a camera looks at was recorded.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    /// A lens picture's pixels to a radian.
    Lens(f64),
    /// An ordinary video's height in pixels.
    Flat(f64),
}

/// The radius where the source is at least as fine as the view. At one
/// pixel a soft video (DV scaled up to 1080p) hardly changed: 1.2 levels
/// RMS at full sharpness, against 4.4 at two.
const SHARPEN_RADIUS: f64 = 2.0;
/// The most it grows to, zoomed far in.
const SHARPEN_WIDEST: f64 = 16.0;

/// The lift at full sharpness, per unit of detail.
const SHARPEN_GAIN: f64 = 2.0;
/// Detail left alone, so faint noise in a clear sky isn't lifted, and the
/// most a pixel moves, so hard edges get no wide halos. Of the display range.
const SHARPEN_FROM: f64 = 1.5 / 255.0;
const SHARPEN_MOST: f64 = 0.12;

impl Detail {
    /// For a `width` × `height` picture seen through `camera`, if it does
    /// anything. The radius grows with the view's size, so a bigger export
    /// looks as sharp, and with how many of its pixels one of the source's
    /// covers: the proxy, or a view zoomed far in, has no detail between
    /// neighbouring pixels. A spin's blur is left as it is.
    pub fn of(camera: &crate::view::Camera, width: f64, height: f64, source: Source) -> Option<Detail> {
        let (sharpen, denoise) = (camera.grade.sharpness.clamp(0.0, 1.0), camera.grade.denoise.clamp(0.0, 1.0));
        // The view's pixels to one of the source's, at its middle.
        let stretch = match source {
            Source::Lens(per_radian) => {
                let view = camera.planet.map_or(height / std::f64::consts::PI, |d| height / (2.0 * camera.zoom * (1.0 + d)));
                view / per_radian
            }
            Source::Flat(pixels) => height / (2.0 * camera.crop.half as f64 * pixels),
        };
        let radius = (SHARPEN_RADIUS * (width.min(height) / 1080.0).round().max(1.0).max(stretch)).min(SHARPEN_WIDEST);
        ((sharpen > 0.0 || denoise > 0.0) && camera.blur <= 0.0).then_some(Detail { sharpen, denoise, radius })
    }

    /// The pixel `own` (0..1) with `around(offset)` giving the picture that
    /// many pixels away.
    pub fn pixel(&self, own: [f64; 3], around: impl Fn([f64; 2]) -> [f64; 3]) -> [f64; 3] {
        let l = luma(own);
        let tint = own.map(|v| v - l);
        let (mut light, mut lights) = (l, 1.0);
        let (mut colour, mut colours) = (tint, 1.0);
        let mut mean = 0.0;
        let bell = |d2: f64, width: f64| (-d2 / (2.0 * width * width)).exp();
        let n = if self.denoise > 0.0 { RING.len() } else { 4 };
        for (i, [x, y]) in RING.into_iter().take(n).enumerate() {
            let c = around([x * self.radius, y * self.radius]);
            let k = luma(c);
            // Black is off the picture's edge (or as good as black): it
            // doesn't count, or the edge would get a bright line.
            let off = k < 0.5 / 255.0;
            if i < 4 {
                mean += if off { l } else { k } / 4.0;
            }
            if self.denoise > 0.0 && !off {
                let t = c.map(|v| v - k);
                let dl = (k - l).powi(2);
                let dc = (0..3).map(|j| (t[j] - tint[j]).powi(2)).sum::<f64>();
                let w = bell(dl, NOISE_LUMA * self.denoise);
                light += w * k;
                lights += w;
                let w = bell(dl, 2.0 * NOISE_LUMA * self.denoise) * bell(dc, NOISE_COLOUR * self.denoise);
                for j in 0..3 {
                    colour[j] += w * t[j];
                }
                colours += w;
            }
        }
        let clean = light / lights;
        // What's left of the noise in the four isn't detail either.
        let detail = clean - mean;
        let past = (detail.abs() - SHARPEN_FROM - 0.4 * NOISE_LUMA * self.denoise).max(0.0) * detail.signum();
        let lift = (past * SHARPEN_GAIN * self.sharpen).clamp(-SHARPEN_MOST, SHARPEN_MOST);
        colour.map(|v| (clean + v / colours + lift).clamp(0.0, 1.0))
    }

    /// 8-bit `rgb`, `width` pixels a row, as 0..1 values.
    pub fn apply(&self, rgb: &[u8], width: usize) -> Vec<[f64; 3]> {
        let height = rgb.len() / 3 / width;
        let px = |x: usize, y: usize| {
            let i = (y * width + x) * 3;
            [0, 1, 2].map(|c| rgb[i + c] as f64 / 255.0)
        };
        // The colour at a point between pixels, held at the edges, as the
        // shader draws the picture there.
        let at = |x: f64, y: f64| {
            let (x, y) = (x.clamp(0.0, (width - 1) as f64), y.clamp(0.0, (height - 1) as f64));
            let (x0, y0) = (x as usize, y as usize);
            let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
            let (fx, fy) = (x.fract(), y.fract());
            let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
            [0, 1, 2].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
        };
        let mut out = vec![[0.0; 3]; width * height];
        out.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
            for (x, to) in row.iter_mut().enumerate() {
                *to = self.pixel(px(x, y), |[dx, dy]| at(x as f64 + dx, y as f64 + dy));
            }
        });
        out
    }
}

fn luma(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Where brightening light starts to roll off, in linear light (about
/// 0.66 displayed).
const KNEE: f64 = 0.4;

/// Linear light `x` brightened by `gain`, rolled off above `KNEE` so the
/// source's white (now `gain`) lands on white instead of everything above
/// 1/gain clipping: at +0.5 EV 23% of 0037's summit view had a channel
/// burnt out (user, 2026-10-15: "it burns out highlights very quick").
/// Below the knee, and for gains up to 1, it's the plain gain. The curve
/// k + t/(1 + a·t) leaves the knee at slope 1 and meets white at `gain`.
pub fn shoulder(x: f64, gain: f64) -> f64 {
    if gain <= 1.0 || x <= KNEE {
        return x;
    }
    let a = 1.0 / (1.0 - KNEE) - 1.0 / (gain - KNEE);
    let t = x - KNEE;
    KNEE + t / (1.0 + a * t)
}

/// The temperature and tint that make `rgb` (display-encoded, of something
/// that should be grey or white) neutral, within −1..1.
pub fn white_balance(rgb: [f64; 3]) -> (f64, f64) {
    let [r, g, b] = rgb.map(|v| v.max(1e-4).powf(2.2));
    // r·2^(sT) = b·2^(−sT), and then g·2^(−s·tint) their geometric mean.
    let temperature = ((b / r).log2() / (2.0 * WB_STOPS)).clamp(-1.0, 1.0);
    let (r, b) = (r * 2f64.powf(WB_STOPS * temperature), b * 2f64.powf(-WB_STOPS * temperature));
    let tint = ((g / (r * b).sqrt()).log2() / WB_STOPS).clamp(-1.0, 1.0);
    (temperature, tint)
}

/// A cut's effects from clip time `t`, eased like camera keyframes into the
/// next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectKey {
    pub t: f64,
    #[serde(flatten)]
    pub grade: Grade,
    #[serde(default, skip_serializing_if = "is_smooth")]
    pub ease: Ease,
}

impl crate::view::Timed for EffectKey {
    fn time(&self) -> f64 {
        self.t
    }
    fn set_time(&mut self, t: f64) {
        self.t = t;
    }
}

fn is_smooth(e: &Ease) -> bool {
    *e == Ease::Smooth
}

/// The effects at clip time `t` from `keys` (in time order): held before
/// the first and after the last, none without any.
pub fn grade_at(keys: &[EffectKey], t: f64) -> Grade {
    let i = keys.partition_point(|k| k.t <= t);
    if i == 0 || i == keys.len() {
        return keys.get(i.saturating_sub(1)).map_or_else(Grade::default, |k| k.grade);
    }
    let (a, b) = (&keys[i - 1], &keys[i]);
    let Some(u) = a.ease.shape(((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0)) else { return a.grade };
    let (va, vb) = (a.grade.values(), b.grade.values());
    Grade::from_values(std::array::from_fn(|k| va[k] + (vb[k] - va[k]) * u))
}

#[cfg(test)]
mod tests {
    /// Exposure up rolls the highlights off instead of clipping them, and
    /// leaves everything else as the plain gain did.
    #[test]
    fn exposure_rolls_highlights_off() {
        for gain in [0.5, 1.0] {
            for x in [0.0, 0.3, 0.7, 1.0] {
                assert_eq!(shoulder(x * gain, gain), x * gain);
            }
        }
        for gain in [1.2, 2.0, 4.0] {
            assert_eq!(shoulder(0.3, gain), 0.3);
            assert!((shoulder(gain, gain) - 1.0).abs() < 1e-12, "white lands on white");
            let mut last = 0.0;
            for i in 0..=1000 {
                let x = i as f64 / 1000.0 * gain;
                let y = shoulder(x, gain);
                assert!(y >= last && y <= 1.0 + 1e-12);
                last = y;
            }
            // Smooth at the knee: no step in slope.
            let (d, k) = (1e-6, KNEE);
            assert!(((shoulder(k + d, gain) - shoulder(k, gain)) / d - 1.0).abs() < 1e-4);
        }
    }

    /// A dragged effect keyframe stops a frame short of its neighbours, so
    /// each keeps what it holds.
    #[test]
    fn effect_keys_retime_between_neighbours() {
        let key = |t, exposure| EffectKey { t, grade: Grade { exposure, ..Default::default() }, ease: Ease::Smooth };
        let mut keys = vec![key(1.0, 0.1), key(2.0, 0.2), key(3.0, 0.3)];
        crate::view::retime(&mut keys, 1, 2.5, 0.1);
        assert_eq!(keys[1].t, 2.5);
        crate::view::retime(&mut keys, 1, 9.0, 0.1);
        assert!((keys[1].t - 2.9).abs() < 1e-9 && keys[1].grade.exposure == 0.2);
        crate::view::retime(&mut keys, 0, -5.0, 0.1);
        assert_eq!(keys[0].t, -5.0);
    }

    use super::*;

    #[test]
    fn neutral_leaves_the_picture_and_each_control_moves_it_its_way() {
        let grey = [0.5, 0.5, 0.5];
        let mid = [0.0, 0.0];
        let out = Grade::default().apply(grey, mid, 1.6);
        assert!(out.iter().all(|v| (v - 0.5).abs() < 1e-9), "{out:?}");
        let g = |grade: Grade, c: [f64; 3]| grade.apply(c, mid, 1.6);
        // A stop more light: 2^(1/2.2) brighter in display values.
        assert!((g(Grade { exposure: 1.0, ..Default::default() }, [0.3; 3])[0] - 0.3 * 2f64.powf(1.0 / 2.2)).abs() < 1e-9);
        let warm = g(Grade { temperature: 0.5, ..Default::default() }, grey);
        assert!(warm[0] > warm[1] && warm[1] > warm[2]);
        let bw = g(Grade { saturation: -1.0, ..Default::default() }, [0.8, 0.4, 0.2]);
        assert!((bw[0] - bw[1]).abs() < 1e-9 && (bw[1] - bw[2]).abs() < 1e-9);
        let punchy = g(Grade { contrast: 1.0, ..Default::default() }, [0.75; 3]);
        assert!((punchy[0] - 1.0).abs() < 1e-9);
        // Corners darken, the centre doesn't; a fade takes it all to black.
        let v = Grade { vignette: 1.0, ..Default::default() };
        assert_eq!(v.apply(grey, mid, 1.6), grey);
        assert!(v.apply(grey, [1.0, 1.0], 1.6)[0] < 0.01);
        assert_eq!(Grade { black: 1.0, ..Default::default() }.apply(grey, mid, 1.6), [0.0; 3]);
        // Opacity goes towards black, and its default is the picture whole.
        assert!(Grade::default().opacity == 1.0 && Grade::default().is_neutral());
        assert!((Grade { opacity: 0.25, ..Default::default() }.apply(grey, mid, 1.6)[0] - 0.125).abs() < 1e-9);
    }

    /// Sharpening lifts an edge both ways and leaves flat areas, faint
    /// noise and the picture's own edge against black alone; noise
    /// reduction evens noise out and keeps an edge.
    #[test]
    fn detail_sharpens_edges_and_evens_out_noise() {
        let s = Detail { sharpen: 1.0, denoise: 0.0, radius: 1.0 };
        let grey = |v: f64, d: &Detail, f: &dyn Fn([f64; 2]) -> f64| d.pixel([v; 3], |o| [f(o); 3])[0] - v;
        assert!(grey(0.5, &s, &|_| 0.5).abs() < 1e-9);
        assert!(grey(0.5, &s, &|[x, _]| if x != 0.0 { 0.504 } else { 0.5 }).abs() < 1e-9);
        assert!(grey(0.5, &s, &|[x, _]| if x < 0.0 { 0.0 } else { 0.5 }).abs() < 1e-9);
        assert!(grey(0.6, &s, &|[x, _]| if x < 0.0 { 0.4 } else { 0.6 }) > 0.05);
        assert!(grey(0.4, &s, &|[x, _]| if x < 0.0 { 0.6 } else { 0.4 }) < -0.05);
        assert!((grey(0.8, &s, &|_| 0.1) - SHARPEN_MOST).abs() < 1e-9);
        let d = Detail { sharpen: 0.0, denoise: 1.0, radius: 1.0 };
        // A speck 5 levels up comes most of the way down.
        assert!(grey(0.52, &d, &|_| 0.5) < -0.017);
        // An edge stays put.
        assert!(grey(0.7, &d, &|[x, _]| if x < 0.0 { 0.3 } else { 0.7 }).abs() < 1e-3);
        // A colour speck goes, its brightness kept.
        let own = [0.55, 0.49, 0.5];
        let c = d.pixel(own, |_| [luma(own); 3]);
        assert!((c[0] - c[1]).abs() < 0.01 && (luma(c) - luma(own)).abs() < 1e-6, "{c:?}");
        // The same picture from a softer source, or zoomed in on, is
        // sharpened from further away.
        let mut camera = crate::view::View::home(crate::view::Projection::Perspective).camera();
        camera.grade.sharpness = 1.0;
        let radius = |c: &crate::view::Camera, source| Detail::of(c, 1920.0, 1080.0, source).unwrap().radius;
        assert_eq!(radius(&camera, Source::Flat(1080.0)), 2.0);
        assert_eq!(radius(&camera, Source::Flat(540.0)), 4.0);
        camera.crop.half /= 2.0;
        assert_eq!(radius(&camera, Source::Flat(1080.0)), 4.0);
        assert!(radius(&camera, Source::Lens(300.0)) > radius(&camera, Source::Lens(1100.0)));
        // Written only when set, so older projects read and save as before.
        let key = EffectKey { t: 1.0, grade: Grade { sharpness: 0.5, ..Default::default() }, ease: Ease::Smooth };
        assert_eq!(serde_json::to_string(&key).unwrap(), r#"{"t":1.0,"sharpness":0.5}"#);
    }

    #[test]
    fn white_balance_neutralises_a_colour_cast() {
        let cast = [0.62, 0.55, 0.42];
        let (temperature, tint) = white_balance(cast);
        let out = Grade { temperature, tint, ..Default::default() }.apply(cast, [0.0, 0.0], 1.0);
        assert!((out[0] - out[1]).abs() < 1e-6 && (out[1] - out[2]).abs() < 1e-6, "{out:?}");
    }

    #[test]
    fn effect_keys_ease_and_hold() {
        let key = |t, exposure, ease| EffectKey { t, grade: Grade { exposure, ..Default::default() }, ease };
        let keys = [key(10.0, 0.0, Ease::Linear), key(20.0, 1.0, Ease::Hold), key(30.0, -1.0, Ease::Smooth)];
        assert_eq!(grade_at(&keys, 5.0).exposure, 0.0);
        assert_eq!(grade_at(&keys, 15.0).exposure, 0.5);
        assert_eq!(grade_at(&keys, 25.0).exposure, 1.0);
        assert_eq!(grade_at(&keys, 40.0).exposure, -1.0);
        assert!(grade_at(&[], 3.0).is_neutral());
        // Only what's set is written.
        let json = serde_json::to_string(&key(10.0, 0.5, Ease::Smooth)).unwrap();
        assert_eq!(json, r#"{"t":10.0,"exposure":0.5}"#);
        let old: EffectKey = serde_json::from_str(r#"{"t":1.0,"vignette":0.5}"#).unwrap();
        assert_eq!(old.grade.opacity, 1.0);
        let faded = EffectKey { t: 2.0, grade: Grade { opacity: 0.5, ..Default::default() }, ease: Ease::Smooth };
        assert_eq!(serde_json::to_string(&faded).unwrap(), r#"{"t":2.0,"opacity":0.5}"#);
        // Eased like the rest.
        let keys = [EffectKey { t: 0.0, ..faded }, EffectKey { t: 10.0, grade: Grade::default(), ease: Ease::Linear }];
        assert!((grade_at(&[EffectKey { ease: Ease::Linear, ..keys[0] }, keys[1]], 5.0).opacity - 0.75).abs() < 1e-9);
    }
}
