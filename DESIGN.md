---
version: alpha
name: OpenSH CLI Spec
description: Ghostty and Vercel-inspired monochrome CLI specification for OpenSH (opsh) — near-black obsidian surfaces, 1px structural hairlines, Geist display/body paired with JetBrains Mono terminal telemetry, and a single restrained amber safety-guard accent.
---

# OpenSH Design System

## Overview

OpenSH (`opsh`) is a cross-platform natural-language shell written in pure Python stdlib with an optional PyO3 Rust AST safety engine (`opensh_fast`). Its documentation and landing surface speaks directly to systems and terminal engineers: calm monochrome obsidian canvas, high-contrast hairline rules, authentic terminal output, and zero decorative gradients, ambient glow blobs, or emoji clutter.

## Colors

- **Obsidian Canvas (`#09090b`)**: Primary viewport background. Pure near-black canvas without radial washes or backdrop blobs.
- **Surface Elevated (`#111114`)**: Container fill for installer blocks, specification tables, and terminal chrome headers.
- **Code Well (`#050507`)**: Deep recessed background for terminal transcripts and command strings.
- **Hairline (`rgba(255, 255, 255, 0.10)`)**: 1 px structural dividers across header, cards, and table rows.
- **Hairline Strong (`rgba(255, 255, 255, 0.20)`)**: Focus and active tab border contrast.
- **Primary Ink (`#fafafa`)**: Headlines, active commands, and primary button fill.
- **Secondary Ink (`#a1a1aa`)**: Body descriptions, specifications, and inactive navigation links.
- **Muted Ink (`#71717a`)**: Prompt prefixes, metadata labels, and table captions.
- **Amber Signal (`#f59e0b`)**: Sole functional accent (under 5% viewport coverage) marking translated shell output (`->`), safety-guard prompts, and active platform indicator.

```yaml
colors:
  primary: "#fafafa"
  on-primary: "#09090b"
  accent: "#f59e0b"
  accent-soft: "rgba(245, 158, 11, 0.12)"
  canvas: "#09090b"
  surface: "#111114"
  surface-deep: "#050507"
  hairline: "rgba(255, 255, 255, 0.10)"
  hairline-strong: "rgba(255, 255, 255, 0.20)"
  ink: "#fafafa"
  body: "#a1a1aa"
  muted: "#71717a"
  semantic-danger: "#ef4444"
  semantic-success: "#22c55e"
```

## Typography

Two open-source faces carry the entire interface: **Geist** (`400`, `500`, `600`) for narrative and structural UI, and **JetBrains Mono** (`400`, `500`) for shell prompts, generated commands, AST rules, and tabular benchmarks. Display weight never exceeds `600`; tabular numerals (`font-variant-numeric: tabular-nums`) are enforced on all timings and speedups.

```yaml
typography:
  display-xl:
    fontFamily: "'Geist', -apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: 48px
    fontWeight: 600
    lineHeight: 1.06
    letterSpacing: -0.03em
  heading-md:
    fontFamily: "'Geist', -apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: 22px
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: -0.02em
  body-lg:
    fontFamily: "'Geist', -apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: 17px
    fontWeight: 400
    lineHeight: 1.55
  body-sm:
    fontFamily: "'Geist', -apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.5
  caption-mono:
    fontFamily: "'JetBrains Mono', ui-monospace, monospace"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.4
  code:
    fontFamily: "'JetBrains Mono', ui-monospace, monospace"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.6
```

## Layout

- **Grid**: 1160 px max container width, 24 px desktop gutters, 16 px mobile gutters, strictly aligned to a 4 px spacing grid.
- **Asymmetric Hero Split**: Left column (5 cols) presents the plain sentence-case statement, single primary install CTA, and secondary GitHub link; right column (7 cols) shows a recessed terminal session contrasting plain-English translation with a destructive-command confirmation intercept.
- **Calm Breathing Zones**: Generous 56–72 px section cadence separated by `1px` full-width hairlines.

```yaml
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
  xl: 32px
  2xl: 48px
  section: 64px
```

## Elevation & Depth

Flat surface stepping (`#09090b` canvas -> `#111114` panels -> `#050507` terminal wells) bordered by `1px` structural hairlines. Zero drop-shadow glows, zero radial gradient blobs, zero glass blur.

## Shapes

Tight architectural radii: `4px` for inline keycaps/badges, `6px` for buttons and tabs, `8px` for terminal panes and spec tables.

```yaml
rounded:
  xs: 4px
  sm: 6px
  md: 8px
  full: 9999px
```

## Motion & Micro-interaction

Transitions are confined to `border-color`, `background-color`, and `color` over `140ms cubic-bezier(0.22, 1, 0.36, 1)`. Zero looping animations, zero transform jumps, and full `prefers-reduced-motion: reduce` support.

```yaml
motion:
  state-change:
    duration: 140ms
    delay: 0ms
    timingFunction: cubic-bezier(0.22, 1, 0.36, 1)
```

## Voice & Content Strategy

- **Tone**: Factual, terse, engineered. Plain verbs without hype ("Talk to your terminal in plain English").
- **Capitalization**: Sentence case on all headings, tabs, and buttons; monospace lowercase/camelCase strictly for symbols and flags.
- **Zero Emojis**: No emoji icons anywhere in navigation, feature headings, or install controls.

## Components

```yaml
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.sm}"
    padding: "10px 18px"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.sm}"
    padding: "10px 18px"
  terminal-well:
    backgroundColor: "{colors.surface-deep}"
    textColor: "{colors.ink}"
    typography: "{typography.code}"
    rounded: "{rounded.md}"
    padding: "{spacing.lg}"
```

## Do's and Don'ts

- **Do** keep `{colors.accent}` (`#f59e0b`) restricted to command translation arrows, active platform tabs, and safety-guard highlights.
- **Do** render every benchmark timing and speedup in `JetBrains Mono` with `tabular-nums`.
- **Don't** add radial color blobs, top glow lines, emoji icons, or gradient text clips.
- **Don't** push Geist font weights past `600`.
