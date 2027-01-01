/**
 * Semantic design tokens wrapping the Tailwind theme entries defined in nsh.json.
 * Presentation code consumes these roles instead of raw hex colors.
 *
 * Glass surfaces use NSH's native material (`glassEffect`: AppKit
 * NSGlassEffectView / Liquid Glass on Apple platforms, matching material on
 * Android 13+) with `backdrop-blur-xl` as the fallback. Fills and borders are
 * kept off the glass so its rim, refraction and pointer highlight stay visible.
 */

export const T = {
  // App background
  surface: "bg-surface-light dark:bg-surface-dark",

  // Solid Apple-style surfaces
  glassSurface: "bg-card-light dark:bg-card-dark rounded-card shadow-sm",
  glassSoft: "bg-card-light dark:bg-card-dark rounded-card",
  glassControl: "bg-card-light dark:bg-card-dark rounded-control border border-line-light dark:border-line-dark",
  glassField: "bg-card-light dark:bg-card-dark rounded-control border border-line-light dark:border-line-dark",
  card: "bg-card-light dark:bg-card-dark rounded-card shadow-sm",
  cardSoft: "bg-card-light dark:bg-card-dark rounded-card",
  hairline: "border-line-light dark:border-line-dark",
  divider: "h-px bg-line-light/80 dark:bg-white/10",

  // Text hierarchy
  textPrimary: "text-ink-light dark:text-ink-dark",
  textMuted: "text-subtle-light dark:text-subtle-dark",
  textAccent: "text-accent-light dark:text-accent-dark",
  textSuccess: "text-success",
  textWarning: "text-warning",
  textRecording: "text-recording",
  tabular: "tabular-nums",

  // Interactive accents & focus ring
  accentBg: "bg-accent-light dark:bg-accent-dark",
  accentHover: "hover:bg-accent-hover-light dark:hover:bg-accent-hover-dark",
  focusRing: "focus-visible:outline-2 focus-visible:outline-accent-light dark:focus-visible:outline-accent-dark focus-visible:outline-offset-2",

  // Motion tokens
  motionInstant: "transition-colors duration-120 ease-out motion-reduce:transition-none",
  motionPress: "transition-transform duration-180 ease-settle active:scale-[0.97] motion-reduce:active:scale-100 motion-reduce:transition-none",
  motionControl: "transition duration-180 ease-settle active:scale-[0.97] motion-reduce:active:scale-100 motion-reduce:transition-none",
} as const;

/** Native glass style helpers for `style` overrides (`glass` class sets regular). */
export const glassRegular = (tint?: string) =>
  tint
    ? ({
        glassEffect: "regular",
        backdropFilter: "blur(20px)",
        glassTintColor: tint,
      } as const)
    : ({ glassEffect: "regular", backdropFilter: "blur(20px)" } as const);

export const glassInteractive = (tint?: string) =>
  tint
    ? ({
        glassEffect: "regular interactive",
        backdropFilter: "blur(20px)",
        glassTintColor: tint,
      } as const)
    : ({ glassEffect: "regular interactive", backdropFilter: "blur(20px)" } as const);
