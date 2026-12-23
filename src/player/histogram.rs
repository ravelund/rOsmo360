//! The histogram at the top of the Effects panel: how the picture's
//! brightness and colours spread from black to white, after the cut's LUT
//! and effects, so burnt-out or crushed parts show while exposure is set.
//!
//! Counted on the CPU from points spread over the view, each sampled from
//! the decoded frame as the shader maps it. Noise reduction and sharpening
//! are left out: they hardly move it.

use super::gpu::Rig;
use super::source::Frame;
use crate::ffmpeg::Flat;
use crate::stitch::{M3, apply};
use crate::view::Camera;
use iced::widget::canvas::{self, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, mouse};
use rayon::prelude::*;

pub const HEIGHT: f32 = 84.0;
const BINS: usize = 128;
/// Points sampled across and down the view.
const ACROSS: usize = 160;
const DOWN: usize = 90;

/// Colour at a point of the view (fractions of it), before the look: from
/// the lens that weighs most there, as the blend would, or an ordinary
/// video's picture cropped as the shader crops it. `None` off the picture.
pub fn picture_at(frame: &Frame, rig: &Rig, flat: Option<Flat>, camera: &Camera, rig_from_view: M3, aspect: f64, [fx, fy]: [f64; 2]) -> Option<[f64; 3]> {
    let ndc = [2.0 * fx - 1.0, 2.0 * fy - 1.0];
    if let Some(flat) = flat {
        let picture = frame.pictures.first().map_or(1.0, |p| p.width as f64 / p.height as f64);
        let [u, v] = camera.flat_uv(aspect, picture, ndc)?;
        return frame.flat_rgb_at(u, v, flat.hdr);
    }
    let d = apply(rig_from_view, apply(camera.user, camera.ray(aspect, ndc)));
    let weight = |(l, h): &(&crate::stitch::Lens, (f64, f64, f64, f64))| l.blend.weight(h.2) * h.3;
    let (lens, (u, v, _, _)) = rig.lenses.iter().filter_map(|l| l.project(d).map(|h| (l, h))).max_by(|a, b| weight(a).total_cmp(&weight(b)))?;
    frame.rgb_at(lens, rig.tracks[lens.input], u, v)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    /// Red, green, blue and brightness: how many points fell in each bin.
    bins: [[u32; BINS]; 4],
    /// Percent of the picture that's black, and with a channel burnt out.
    pub black: f64,
    pub white: f64,
}

impl Histogram {
    pub fn of(frame: &Frame, rig: &Rig, flat: Option<Flat>, camera: &Camera, rig_from_view: M3, aspect: f64) -> Histogram {
        let lut = camera.lut.map(crate::lut::get);
        let colours: Vec<[f64; 3]> = (0..DOWN)
            .into_par_iter()
            .flat_map_iter(|y| (0..ACROSS).map(move |x| [(x as f64 + 0.5) / ACROSS as f64, (y as f64 + 0.5) / DOWN as f64]))
            .filter_map(|at| {
                let mut c = picture_at(frame, rig, flat, camera, rig_from_view, aspect, at)?;
                if let Some(lut) = &lut {
                    c = lut.blend(c, camera.grade.lut.clamp(0.0, 1.0));
                }
                Some(if camera.grade.is_neutral() { c } else { camera.grade.apply(c, at.map(|v| 2.0 * v - 1.0), aspect) })
            })
            .collect();
        Histogram::count(&colours)
    }

    fn count(colours: &[[f64; 3]]) -> Histogram {
        let mut bins = [[0; BINS]; 4];
        let (mut black, mut white) = (0, 0);
        for c in colours {
            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            for (bins, v) in bins.iter_mut().zip([c[0], c[1], c[2], l]) {
                bins[((v.clamp(0.0, 1.0) * BINS as f64) as usize).min(BINS - 1)] += 1;
            }
            black += c.iter().all(|&v| v < 0.5 / 255.0) as usize;
            white += c.iter().any(|&v| v > 254.5 / 255.0) as usize;
        }
        let percent = |n: usize| 100.0 * n as f64 / colours.len().max(1) as f64;
        Histogram { bins, black: percent(black), white: percent(white) }
    }
}

impl<M> canvas::Program<M> for Histogram {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), theme.extended_palette().background.weak.color);
        let text = theme.palette().text;
        for q in 1..4 {
            let x = w * q as f32 / 4.0;
            frame.stroke(&Path::line(Point::new(x, 0.0), Point::new(x, h)), Stroke::default().with_width(1.0).with_color(Color { a: 0.12, ..text }));
        }
        // The ends are left out of the scale, or a burnt-out sky would
        // flatten everything else.
        let top = self.bins.iter().flat_map(|b| &b[1..BINS - 1]).copied().max().unwrap_or(0).max(1) as f32;
        let at = |i: usize, n: u32| Point::new(w * i as f32 / (BINS - 1) as f32, h - (h - 2.0) * (n as f32 / top).min(1.0));
        let colours = [Color::from_rgba(0.95, 0.25, 0.25, 0.45), Color::from_rgba(0.25, 0.8, 0.35, 0.45), Color::from_rgba(0.3, 0.5, 1.0, 0.45)];
        for (bins, colour) in self.bins.iter().zip(colours) {
            let area = Path::new(|p| {
                p.move_to(Point::new(0.0, h));
                bins.iter().enumerate().for_each(|(i, &n)| p.line_to(at(i, n)));
                p.line_to(Point::new(w, h));
                p.close();
            });
            frame.fill(&area, colour);
        }
        let line = Path::new(|p| {
            p.move_to(at(0, self.bins[3][0]));
            self.bins[3].iter().enumerate().skip(1).for_each(|(i, &n)| p.line_to(at(i, n)));
        });
        frame.stroke(&line, Stroke::default().with_width(1.2).with_color(Color { a: 0.85, ..text }));
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_where_the_colours_are() {
        let h = Histogram::count(&[[0.0; 3], [0.5; 3], [1.0, 0.5, 0.5], [1.0; 3]]);
        assert_eq!((h.black, h.white), (25.0, 50.0));
        assert_eq!((h.bins[0][0], h.bins[0][64], h.bins[0][127]), (1, 1, 2));
        assert_eq!((h.bins[1][64], h.bins[1][127]), (2, 1));
        assert!(h.bins.iter().all(|b| b.iter().sum::<u32>() == 4));
    }

    /// An ordinary video's grey lands in its bin, follows exposure, and the
    /// bars beside the picture aren't counted.
    #[test]
    fn follows_the_effects() {
        let (w, h) = (64, 64);
        let mut data = vec![126u8; w * h];
        data.resize(w * h * 3 / 2, 128);
        let frame = Frame { pts: 0.0, layout: super::super::source::Layout::PerTrack, pictures: vec![super::super::source::Picture { width: w as u32, height: h as u32, deep: false, data }] };
        let flat = Flat { track: 0, stored: (64, 64), turns: 0, picture: false, hdr: crate::hdr::Hdr::None, full_range: false, bt601: false };
        let rig = Rig::flat(0, crate::hdr::Hdr::None);
        let mut camera = crate::view::View::home(crate::view::Projection::Perspective).camera();
        let look = |camera: &Camera| Histogram::of(&frame, &rig, Some(flat), camera, crate::stitch::IDENTITY, 2.0);
        let peak = |h: &Histogram| h.bins[3].iter().enumerate().max_by_key(|b| b.1).unwrap().0;
        let plain = look(&camera);
        assert_eq!((peak(&plain), plain.black), (64, 0.0));
        camera.grade.exposure = 1.0;
        assert!(peak(&look(&camera)) > 75);
        camera.grade.exposure = -3.0;
        assert!(peak(&look(&camera)) < 30);
    }
}
