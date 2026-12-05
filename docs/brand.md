# Dhammadāna brand kit

One logo, three colours, used by every Dhammadāna product: Bahussuta (learner app), the Saṅgīti studio, and the repos. All files live in [`brand/`](../brand).

![Dhammadāna logo](../brand/logo/dhammadana-logo-512.png)

The logo is a Dhamma wheel (*dhammacakka*, gold) over an open book, held in an open hand (navy): the gift of the Dhamma, *dhammadāna*.

## Colours

Every colour comes from the logo. `brand/tools/extract_palette.py` reads `brand/source/dhammadana_logo.jpg` and:

1. Runs k-means (k = 3) on all pixels: paper 81.5 %, navy 11.0 %, gold 7.5 %. Those centres (#F4F4EF, #263C68, #B8A06A) are pulled towards the background by anti-aliased edges, so they are only a check.
2. Takes paper as the median of all pixels, treats anything more than 60 RGB units from paper as ink, splits the ink in two with k-means, and takes the median of the most solid half of each colour. Those are the brand colours.

| Name | Hex | Role |
| --- | --- | --- |
| Navy | `#1E3560` | Primary. Book and hand. Text, headers, primary buttons. |
| Gold | `#B99957` | Accent. The wheel. Fills, progress, highlights, the logo. |
| Paper | `#F4F5EF` | Background of the logo. Light page background, and text on navy. |

Everything else is derived from those three in OKLCH (same hue, different lightness), so the themes stay in the logo's colour family.

### Theme tokens

`brand/tokens.css` defines them as `--dd-*` CSS variables, light by default and dark under `prefers-color-scheme: dark`. `brand/palette.json` has the same values plus every contrast ratio.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `bg` | `#F4F5EF` | `#0A1424` | Page background |
| `surface` | `#FDFEFA` | `#131E31` | Cards, tiles |
| `surface-2` | `#E7E9E0` | `#202B40` | Inset areas, tracks |
| `border` | `#D1CABC` | `#364051` | Hairlines (decorative) |
| `text` | `#0F1A2F` | `#F4F5EF` | Body text |
| `text-muted` | `#4D5666` | `#AAB1BE` | Secondary text |
| `primary` | `#1E3560` | `#9DB8E8` | Links, selected state, primary buttons |
| `on-primary` | `#F4F5EF` | `#0A1424` | Text on `primary` |
| `primary-soft` | `#D1DFF6` | `#223250` | Selected backgrounds |
| `accent` | `#B99957` | `#B99957` | Gold fills: buttons, progress, the wheel |
| `on-accent` | `#0F1A2F` | `#0A1424` | Text on gold |
| `accent-text` | `#7C5E17` | `#CCAD6E` | Gold-coloured text and icons |
| `accent-soft` | `#F1E3C7` | `#372C15` | Gold-tinted highlights |
| `good` / `good-bg` | `#3F6130` / `#E3ECD8` | `#9CCC83` / `#1C3322` | Correct answer |
| `bad` / `bad-bg` | `#9A3F27` / `#F6E2DA` | `#F0A08C` / `#40221C` | Wrong answer |

`good` and `bad` are functional colours, not from the logo: the logo has no green or red, and right/wrong must not rely on navy versus gold.

### Contrast (WCAG 2.1 AA)

The script checks every text pair against 4.5:1 and exits non-zero if one fails. All pass. Lowest: `accent-text` on `bg`, 5.52 (light); `good` on `good-bg`, 5.82 (light).

Two rules follow from the raw colours:

- **Gold on paper is 2.47:1.** Never use gold (`accent`) for text or for an icon that carries meaning on a light background. Use `accent-text` (#7C5E17) for gold-coloured text, or put dark text (`on-accent`) on a gold fill (6.4:1). The gold wheel in the logo is fine: a logo is exempt.
- **Gold on navy is 4.48:1,** just under 4.5. Fine for large text (≥ 24 px, or ≥ 19 px bold) and graphics (3:1), not for small text.

## Logo files

| File | Use |
| --- | --- |
| `logo/dhammadana-logo.svg` | Full colour, transparent background. Default on light backgrounds. |
| `logo/dhammadana-logo-reverse.svg` | Paper and gold, for dark or navy backgrounds. |
| `logo/dhammadana-logo-mono.svg` | One colour (`currentColor`), for print, stamps, watermarks. |
| `logo/dhammacakka.svg`, `dhammacakka-mono.svg` | The wheel alone, for small spaces and as a decorative motif. |
| `logo/dhammadana-logo-{512,1024,2048}.png` | Raster, transparent background. |
| `icons/app-icon.svg`, `icons/icon-{192,512,1024}.png` | App icon: the full logo on paper. |
| `icons/app-icon-small.svg`, `icons/favicon.svg`, `icons/favicon-{16,32,48}.png` | Below 64 px: the gold wheel on a navy rounded square, because the book and hand lines disappear at that size. |
| `icons/apple-touch-icon.png` | 180 px, for web pages saved to an iPhone home screen. |
| `icons/android/` | Adaptive icon foreground (art inside the 66 dp safe zone) and legacy `ic_launcher` PNGs for each density. Background colour: paper. |
| `icons/ios/` | Full iOS AppIcon set for later (opaque, square; iOS rounds the corners). |
| `icons/github-org-avatar.png` | 500 px square for the GitHub organisation. |

Usage rules:

- Keep clear space around the logo of at least the wheel's hub-to-rim radius on every side.
- Don't recolour, stretch, rotate, outline or add effects. Use the reverse version on dark backgrounds rather than putting the navy logo on navy.
- Don't separate the wheel from the book and hand except as the small-size mark or a motif.
- Minimum size: full logo 64 px wide on screen; below that use the wheel.

## Fonts

Unchanged: EB Garamond for display, Noto Serif for text in the target scripts, the system sans for UI. The logo has no wordmark, so there is no brand typeface to match.

## About the source file

`brand/source/dhammadana_logo.jpg` is 477 × 435 px, an RGB JPEG with an off-white paper background (no transparency) and light JPEG noise (about ±1.6 per channel on the background). It is too small for print. The SVGs are a trace of it: `brand/tools/build_brand.py` upscales it 4×, splits the pixels into navy, gold and paper, traces each colour with potrace and writes every file above. The trace is faithful but not hand-drawn: tiny wobbles in the wheel's spokes come from the source. If a designer redraws the logo, replace the SVGs and re-run the PNG exports.

## Rebuild

```sh
pip install numpy pillow scikit-learn cairosvg   # and the potrace CLI
python3 brand/tools/extract_palette.py brand     # palette.json, tokens.css, contrast check
python3 brand/tools/build_brand.py brand         # SVGs and PNGs
```

## Licence

The brand files fall under the repo default in `REUSE.toml`: CC BY-NC-SA 4.0, © Dhammadāna Commons contributors. That lets others adapt the logo non-commercially. Many open projects instead keep their logo as a mark that forks may not use, so a fork can't pass itself off as Dhammadāna; doing that here means adding a `brand/**` annotation to `REUSE.toml` with a custom licence. Not decided.
