//! Motion: anime.js-style easings, staggered entrances and the dot-matrix field behind the switch.

use crate::theme::{AMBER, BG, FAINT, MUTED, ORANGE};
use gpui::{
    Animation, AnimationExt, Bounds, ElementId, IntoElement, ParentElement, Pixels, Point, Rgba,
    Styled, Window, canvas, div, point, px, quad, rgb, size, transparent_black,
};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

/// anime.js `outExpo`: fast start, long soft landing.
pub fn out_expo(t: f32) -> f32 {
    if t >= 1. {
        1.
    } else {
        1. - 2f32.powf(-10. * t)
    }
}

/// Damped spring, like anime.js `spring({ bounce: 0.25 })`. Overshoots a little, then settles.
pub fn spring(t: f32) -> f32 {
    if t >= 1. {
        return 1.;
    }
    1. - (-6. * t).exp() * (2.4 * PI * t).cos()
}

/// Fades and lifts an element into place. A new `key` replays the entrance.
pub fn enter<E: Styled + IntoElement + 'static>(
    el: E,
    key: impl Into<ElementId>,
    delay_ms: u64,
) -> impl IntoElement {
    const MOVE_MS: u64 = 420;
    let total = delay_ms + MOVE_MS;
    let start = delay_ms as f32 / total as f32;
    el.with_animation(
        key,
        Animation::new(Duration::from_millis(total)),
        move |el, t| {
            let local = out_expo(((t - start) / (1. - start)).clamp(0., 1.));
            el.opacity(local).relative().top(px(10. * (1. - local)))
        },
    )
}

/// Delay for item `i` in a staggered group, like anime.js `stagger(60)`.
pub fn stagger(i: usize) -> u64 {
    60 * i as u64
}

/// Spring-driven value that can change target mid-flight without a jump.
pub struct Tween {
    from: f32,
    to: f32,
    since: Instant,
}

impl Tween {
    const LENGTH: Duration = Duration::from_millis(600);

    pub fn new(at: f32) -> Self {
        Self {
            from: at,
            to: at,
            since: Instant::now(),
        }
    }

    pub fn value(&self) -> f32 {
        let t = self.since.elapsed().as_secs_f32() / Self::LENGTH.as_secs_f32();
        self.from + (self.to - self.from) * spring(t.min(1.))
    }

    pub fn moving(&self) -> bool {
        self.since.elapsed() < Self::LENGTH
    }

    /// Starts moving toward `to` from wherever the value is now.
    pub fn set(&mut self, to: f32) {
        if to != self.to {
            self.from = self.value();
            self.to = to;
            self.since = Instant::now();
        }
    }
}

/// Connection phase that drives the dot field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Off,
    Busy,
    On,
}

pub const SWITCH_W: f32 = 96.;
pub const SWITCH_H: f32 = 52.;
pub const KNOB_INSET: f32 = 5.;
pub const KNOB: f32 = SWITCH_H - 2. * KNOB_INSET;
pub const KNOB_TRAVEL: f32 = SWITCH_W - KNOB - 2. * KNOB_INSET;

const SPACING: f32 = 11.;
const MAX_DOT: f32 = 5.;
const RIPPLE: Duration = Duration::from_millis(1600);
const BUSY_PERIOD: f32 = 1.1;
/// Empty ring between the switch edge and the first dots.
const GAP: f32 = 4.;
/// Dot sizes the field may use. Few steps read as pixel art, many read as a blur.
const LEVELS: [f32; 4] = [0.4, 0.6, 0.8, 1.];
/// Pixel animation runs on whole frames at this rate, like a sprite.
pub const FPS: f32 = 12.;

/// 4×4 Bayer matrix. Fixed to the grid, so the pattern stays still while the tone moves.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Ordered-dither threshold for grid cell (c, r), between 0 and 1.
pub fn bayer(c: usize, r: usize) -> f32 {
    (BAYER[r % 4][c % 4] as f32 + 0.5) / 16.
}

/// Rounds a time down to whole sprite frames.
pub fn frames(secs: f32) -> f32 {
    (secs * FPS).floor() / FPS
}

/// Quantizes `v` (0 to 1) to one of [`LEVELS`] with ordered dithering. 0 means no dot.
fn dither_level(v: f32, c: usize, r: usize) -> f32 {
    let i = (v * LEVELS.len() as f32 + bayer(c, r)).floor() - 1.;
    if i < 0. {
        0.
    } else {
        LEVELS[(i as usize).min(LEVELS.len() - 1)]
    }
}

fn paint_dot(window: &mut Window, origin: Point<Pixels>, x: f32, y: f32, d: f32, color: Rgba) {
    window.paint_quad(quad(
        Bounds::new(
            point(origin.x + px(x - d / 2.), origin.y + px(y - d / 2.)),
            size(px(d), px(d)),
        ),
        px(d / 2.),
        color,
        px(0.),
        transparent_black(),
        Default::default(),
    ));
}

/// Halftone dot grid around the switch at its center. Dots hug the switch edge and swell
/// toward the knob at `knob` (0 off, 1 on), so the glow travels with it. A phase change sends
/// a ripple out from the knob, and a busy phase pulses from it until it settles. Tones snap to
/// four dot sizes through a Bayer dither, and time moves in sprite frames.
pub fn dot_field(phase: Phase, changed: Instant, knob: f32, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let since = changed.elapsed();
            let secs = frames(since.as_secs_f32());
            let rippling = since < RIPPLE;
            if rippling || phase == Phase::Busy {
                window.request_animation_frame();
            }
            let color: Rgba = rgb(match phase {
                Phase::Off => FAINT,
                Phase::Busy => AMBER,
                Phase::On => ORANGE,
            });
            let base = match phase {
                Phase::Off => 0.4,
                Phase::Busy => 0.55,
                Phase::On => 1.,
            };
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let center = (w / 2., h / 2.);
            let knob_x = center.0 - KNOB_TRAVEL / 2. + KNOB_TRAVEL * knob;
            let reach = w.max(h) * 0.5;
            let cols = (w / SPACING) as usize;
            let rows = (h / SPACING) as usize;
            let offset = (
                (w - (cols - 1) as f32 * SPACING) / 2.,
                (h - (rows - 1) as f32 * SPACING) / 2.,
            );
            let radius = SWITCH_H / 2.;

            for r in 0..rows {
                for c in 0..cols {
                    let x = offset.0 + c as f32 * SPACING;
                    let y = offset.1 + r as f32 * SPACING;
                    let qx = ((x - center.0).abs() - (SWITCH_W / 2. - radius)).max(0.);
                    let edge = (qx * qx + (y - center.1).powi(2)).sqrt() - radius;
                    if edge < GAP {
                        continue;
                    }
                    let d = ((x - knob_x).powi(2) + ((y - center.1) * 1.5).powi(2)).sqrt() / reach;
                    let glow = (1. - d).max(0.).powf(1.6);
                    let halo = (-(edge - GAP) / 14.).exp() * 0.8;
                    let mut v = base * (glow + halo);
                    if rippling {
                        let p = secs / RIPPLE.as_secs_f32();
                        let front = out_expo(p) * 1.2;
                        v += (-((d - front) / 0.07).powi(2)).exp() * (1. - p);
                    }
                    if phase == Phase::Busy {
                        let front = (secs / BUSY_PERIOD).fract() * 1.2;
                        v += (-((d - front) / 0.1).powi(2)).exp() * 0.6;
                    }
                    let level = dither_level(v.min(1.), c, r);
                    if level == 0. {
                        continue;
                    }
                    let mut fill = color;
                    fill.a = 0.3 + 0.7 * level;
                    paint_dot(window, bounds.origin, x, y, MAX_DOT * level, fill);
                }
            }
        },
    )
    .w_full()
    .h(px(height))
}

/// Dot-matrix traffic graph. Download dots rise from the middle line in `down_color`, upload
/// dots hang below it in grey. Each of the `slots` columns is one sample; the newest is on the
/// right.
pub fn dot_graph(samples: Vec<(f64, f64)>, slots: usize, down_color: u32) -> impl IntoElement {
    const STEP: f32 = 5.;
    const DOT: f32 = 3.5;
    const HALF_ROWS: usize = 4;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let pitch = w / slots as f32;
            let peak = samples.iter().map(|&(d, u)| d.max(u)).fold(1024., f64::max);
            let mid = h / 2.;
            let mut faint: Rgba = rgb(FAINT);
            faint.a = 0.4;
            for i in 0..slots {
                let x = w - (i as f32 + 0.5) * pitch;
                let Some(&(down, up)) = samples.iter().rev().nth(i) else {
                    paint_dot(window, bounds.origin, x, mid, 1.5, faint);
                    continue;
                };
                paint_dot(window, bounds.origin, x, mid, 2., faint);
                for (value, color, dir) in [(down, down_color, -1.), (up, MUTED, 1.)] {
                    let n = ((value / peak).sqrt() * HALF_ROWS as f64).ceil() as usize;
                    for k in 0..n.min(HALF_ROWS) {
                        let mut fill: Rgba = rgb(color);
                        fill.a = if k + 1 == n { 0.55 } else { 1. };
                        let y = mid + dir * (k as f32 + 1.) * STEP;
                        paint_dot(window, bounds.origin, x, y, DOT, fill);
                    }
                }
            }
        },
    )
    .w_full()
    .h(px(STEP * (2 * HALF_ROWS + 1) as f32 + 2.))
}

/// Three dots that light one after another, stepped like a sprite. For busy buttons.
pub fn dot_loader(color: u32) -> impl IntoElement {
    div().flex().gap(px(3.)).with_animation(
        "dot-loader",
        Animation::new(Duration::from_millis(750)).repeat(),
        move |el, t| {
            let lit = (t * 3.) as usize;
            el.children((0..3).map(|i| {
                div()
                    .size(px(4.))
                    .rounded_full()
                    .bg(rgb(color))
                    .opacity(if i == lit { 1. } else { 0.3 })
            }))
        },
    )
}

/// Reveals its content through an ordered dither, like a sprite fading in on old hardware.
/// A new `key` plays it again.
pub fn dither_in<E: IntoElement + 'static>(
    content: E,
    key: impl Into<ElementId>,
) -> impl IntoElement {
    const CELL: f32 = 6.;
    const STEPS: f32 = 6.;
    div()
        .relative()
        .child(content)
        .child(div().absolute().inset_0().with_animation(
            key,
            Animation::new(Duration::from_millis(380)),
            |el, t| {
                let t = (t * STEPS).floor() / STEPS;
                el.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window, _| {
                            if t >= 1. {
                                return;
                            }
                            let bg: Rgba = rgb(BG);
                            let cols = (f32::from(bounds.size.width) / CELL).ceil() as usize;
                            let rows = (f32::from(bounds.size.height) / CELL).ceil() as usize;
                            for r in 0..rows {
                                for c in 0..cols {
                                    if bayer(c, r) < t {
                                        continue;
                                    }
                                    window.paint_quad(quad(
                                        Bounds::new(
                                            point(
                                                bounds.origin.x + px(c as f32 * CELL),
                                                bounds.origin.y + px(r as f32 * CELL),
                                            ),
                                            size(px(CELL), px(CELL)),
                                        ),
                                        px(0.),
                                        bg,
                                        px(0.),
                                        transparent_black(),
                                        Default::default(),
                                    ));
                                }
                            }
                        },
                    )
                    .size_full(),
                )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_start_at_zero_and_end_at_one() {
        for ease in [out_expo, spring] {
            assert!(ease(0.).abs() < 0.01);
            assert_eq!(ease(1.), 1.);
        }
    }

    #[test]
    fn tween_retargets_from_current_value() {
        let mut t = Tween::new(0.);
        t.set(1.);
        t.set(0.);
        assert!(t.value() < 0.05 && t.moving());
    }

    #[test]
    fn bayer_covers_every_threshold_once() {
        let mut seen: Vec<f32> = (0..16).map(|i| bayer(i % 4, i / 4)).collect();
        seen.sort_by(f32::total_cmp);
        assert!(
            seen.windows(2)
                .all(|w| (w[1] - w[0] - 1. / 16.).abs() < 1e-6)
        );
    }

    #[test]
    fn dither_level_spans_off_to_full() {
        assert_eq!(dither_level(0., 0, 0), 0.);
        assert_eq!(dither_level(1., 3, 3), 1.);
    }

    #[test]
    fn spring_overshoots() {
        assert!((0..100).map(|i| spring(i as f32 / 100.)).any(|v| v > 1.));
    }
}
