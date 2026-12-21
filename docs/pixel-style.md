# Pixel style

Rat WARP draws its motion and status with dots, in the style of old dot-matrix screens. These
rules keep that look consistent.

## Rules

- **One grid.** Dots sit on fixed grid cells. Only their size and color change, never their
  place. The eye reads a fixed grid as a screen and a moving one as noise.
- **Few tones.** A dot has one of four sizes (`LEVELS` in `src/motion.rs`). Few steps read as
  pixel art, many steps read as a blur.
- **Ordered dither, not noise.** Between two sizes, a 4×4 Bayer matrix decides which dots step
  up. The matrix is fixed to the grid, so a moving glow does not shimmer. Random or
  error-diffusion dither fizzes in animation.
- **Sprite frames.** Pixel animation steps at 12 frames per second (`FPS`). Controls such as the
  switch knob stay smooth at the display rate, so the contrast shows which parts are "pixel".
- **Use it sparingly.** Dots mark live or important things: the switch field, the traffic
  graph, loaders and page reveals. Text, panels and buttons stay plain so the dots stand out.
- **Color means state.** Orange is on, amber is busy, grey is off. Blue is only for actions.

## Where it appears

| Place | Element |
| --- | --- |
| Home | Dot field around the switch, traffic graph, Geist Pixel status title |
| Settings | Dither reveal when a page opens, square marks in front of captions |
| Buttons and loading text | Three-dot loader |
| Setup | Logo drawn as dots |

## Sources

- Bayer, "An optimum method for two-level rendition of continuous-tone pictures", 1973.
- Pixel art practice: limited palettes, band shading, and ordered dithering for animation.
