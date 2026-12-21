//! Motion: anime.js-style easings, staggered entrances and the dot-matrix field behind the switch.

use crate::theme::{AMBER, FAINT, ORANGE};
use gpui::{
    Animation, AnimationExt, Bounds, ElementId, IntoElement, Pixels, Rgba, Styled, canvas, point,
    px, quad, rgb, size, transparent_black,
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

/// Connection phase that drives the dot field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Off,
    Busy,
    On,
}

const SPACING: f32 = 11.;
const MAX_DOT: f32 = 5.;
const RIPPLE: Duration = Duration::from_millis(1600);
const BUSY_PERIOD: f32 = 1.1;
/// Half size of the empty area around the switch, so no dot touches it.
const CLEAR: (f32, f32) = (62., 36.);

/// Halftone dot grid. Dot size follows a radial glow around the switch. A phase change sends
/// a ripple through the grid, and a busy phase pulses until it settles.
pub fn dot_field(phase: Phase, changed: Instant, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let since = changed.elapsed();
            let secs = since.as_secs_f32();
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
                Phase::Off => 0.3,
                Phase::Busy => 0.45,
                Phase::On => 1.,
            };
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let center = (w / 2., h / 2.);
            let reach = w.max(h) * 0.5;
            let cols = (w / SPACING) as i32;
            let rows = (h / SPACING) as i32;
            let offset = (
                (w - (cols - 1) as f32 * SPACING) / 2.,
                (h - (rows - 1) as f32 * SPACING) / 2.,
            );

            for r in 0..rows {
                for c in 0..cols {
                    let x = offset.0 + c as f32 * SPACING;
                    let y = offset.1 + r as f32 * SPACING;
                    let d =
                        ((x - center.0).powi(2) + ((y - center.1) * 1.6).powi(2)).sqrt() / reach;
                    if (x - center.0).abs() < CLEAR.0 && (y - center.1).abs() < CLEAR.1 {
                        continue;
                    }
                    let mut v = base * (1. - d).max(0.).powf(1.5);
                    if rippling {
                        let p = secs / RIPPLE.as_secs_f32();
                        let front = 0.2 + (1. - (1. - p).powi(2)) * 1.1;
                        let fade = 1. - p;
                        v += (-((d - front) / 0.08).powi(2)).exp() * fade;
                    }
                    if phase == Phase::Busy {
                        let front = (secs / BUSY_PERIOD).fract() * 1.2;
                        v += (-((d - front) / 0.1).powi(2)).exp() * 0.6;
                    }
                    let v = v.min(1.);
                    if v < 0.04 {
                        continue;
                    }
                    let size_px = MAX_DOT * v.sqrt();
                    let mut fill = color;
                    fill.a = 0.35 + 0.65 * v;
                    window.paint_quad(quad(
                        Bounds::new(
                            point(
                                bounds.origin.x + px(x - size_px / 2.),
                                bounds.origin.y + px(y - size_px / 2.),
                            ),
                            size(px(size_px), px(size_px)),
                        ),
                        px(size_px / 2.),
                        fill,
                        px(0.),
                        transparent_black(),
                        Default::default(),
                    ));
                }
            }
        },
    )
    .w_full()
    .h(px(height))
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
    fn spring_overshoots() {
        assert!((0..100).map(|i| spring(i as f32 / 100.)).any(|v| v > 1.));
    }
}
