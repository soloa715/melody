// Animation Presets - Matching the PoC styles

export type AnimationType =
  | 'glow'
  | 'bounce'
  | 'shake'
  | 'scale'
  | 'rotate'
  | 'gradient'
  | 'slide'
  | 'wave'
  | 'pulse'
  | 'flip';

export interface AnimationConfig {
  name: AnimationType;
  label: string;
  description: string;
  cssClass: string;
  keyframes: string;
  defaultDuration: string;
  defaultTiming: string;
}

export const ANIMATIONS: AnimationConfig[] = [
  {
    name: 'glow',
    label: 'Glow Pulse',
    description: 'Pulsing text shadow glow effect',
    cssClass: 'anim-glow',
    keyframes: `
@keyframes glowPulse {
  0%, 100% { text-shadow: 0 0 4px currentColor, 0 0 12px currentColor, 0 0 24px currentColor; }
  50% { text-shadow: 0 0 8px currentColor, 0 0 24px currentColor, 0 0 40px currentColor; }
}
`,
    defaultDuration: '1.2s',
    defaultTiming: 'ease-in-out infinite',
  },
  {
    name: 'bounce',
    label: 'Bounce',
    description: 'Bouncy scale and translate animation',
    cssClass: 'anim-bounce',
    keyframes: `
@keyframes bounce {
  0% { transform: translateY(0) scale(1); }
  30% { transform: translateY(-14px) scale(1.1); }
  50% { transform: translateY(0) scale(0.95); }
  70% { transform: translateY(-6px) scale(1.03); }
  100% { transform: translateY(0) scale(1); }
}
`,
    defaultDuration: '0.6s',
    defaultTiming: 'ease-in-out',
  },
  {
    name: 'shake',
    label: 'Shake',
    description: 'Horizontal shake animation',
    cssClass: 'anim-shake',
    keyframes: `
@keyframes shake {
  0%, 100% { transform: translateX(0); }
  20% { transform: translateX(-6px); }
  40% { transform: translateX(6px); }
  60% { transform: translateX(-4px); }
  80% { transform: translateX(4px); }
}
`,
    defaultDuration: '0.4s',
    defaultTiming: 'ease-in-out',
  },
  {
    name: 'scale',
    label: 'Scale Pop',
    description: 'Pop-in scale animation',
    cssClass: 'anim-scale',
    keyframes: `
@keyframes scalePop {
  0% { transform: scale(0.6); opacity: 0; }
  50% { transform: scale(1.15); }
  100% { transform: scale(1); opacity: 1; }
}
`,
    defaultDuration: '0.3s',
    defaultTiming: 'cubic-bezier(0.34, 1.56, 0.64, 1)',
  },
  {
    name: 'rotate',
    label: 'Rotate In',
    description: 'Rotation with scale entrance',
    cssClass: 'anim-rotate',
    keyframes: `
@keyframes rotateIn {
  0% { transform: rotate(-12deg) scale(0.8); opacity: 0; }
  60% { transform: rotate(3deg) scale(1.05); }
  100% { transform: rotate(0) scale(1); opacity: 1; }
}
`,
    defaultDuration: '0.5s',
    defaultTiming: 'cubic-bezier(0.34, 1.56, 0.64, 1)',
  },
  {
    name: 'gradient',
    label: 'Gradient Shift',
    description: 'Animated gradient text color',
    cssClass: 'anim-gradient',
    keyframes: `
@keyframes gradientShift {
  0%, 100% { background-position: 0% 50%; }
  50% { background-position: 100% 50%; }
}
`,
    defaultDuration: '2s',
    defaultTiming: 'ease-in-out infinite',
  },
  {
    name: 'slide',
    label: 'Slide Up',
    description: 'Slide up from bottom with fade',
    cssClass: 'anim-slide',
    keyframes: `
@keyframes slideUp {
  0% { transform: translateY(20px); opacity: 0; }
  100% { transform: translateY(0); opacity: 1; }
}
`,
    defaultDuration: '0.4s',
    defaultTiming: 'cubic-bezier(0.25, 0.46, 0.45, 0.94)',
  },
  {
    name: 'wave',
    label: 'Wave',
    description: 'Sequential wave motion across letters',
    cssClass: 'anim-wave',
    keyframes: `
@keyframes wave {
  0%, 100% { transform: translateY(0); }
  50% { transform: translateY(-8px); }
}
`,
    defaultDuration: '1s',
    defaultTiming: 'ease-in-out infinite',
  },
  {
    name: 'pulse',
    label: 'Pulse Scale',
    description: 'Subtle scale pulsing',
    cssClass: 'anim-pulse',
    keyframes: `
@keyframes pulseScale {
  0%, 100% { transform: scale(1); }
  50% { transform: scale(1.05); }
}
`,
    defaultDuration: '1.5s',
    defaultTiming: 'ease-in-out infinite',
  },
  {
    name: 'flip',
    label: 'Flip',
    description: '3D flip animation',
    cssClass: 'anim-flip',
    keyframes: `
@keyframes flipIn {
  0% { transform: rotateX(90deg); opacity: 0; }
  100% { transform: rotateX(0); opacity: 1; }
}
`,
    defaultDuration: '0.5s',
    defaultTiming: 'cubic-bezier(0.34, 1.56, 0.64, 1)',
  },
];

// Generate CSS for all animations
export function generateAnimationCSS(): string {
  return ANIMATIONS.map(a => a.keyframes).join('\n');
}

// Get animation config by name
export function getAnimation(name: AnimationType): AnimationConfig | undefined {
  return ANIMATIONS.find(a => a.name === name);
}

// Color presets for lyrics
export const COLOR_PRESETS = [
  { name: 'Cyan', value: '#00d9ff' },
  { name: 'Magenta', value: '#ff00aa' },
  { name: 'Gold', value: '#ffd700' },
  { name: 'Mint', value: '#00ff88' },
  { name: 'Coral', value: '#ff3366' },
  { name: 'Purple', value: '#aa00ff' },
  { name: 'Orange', value: '#ff8800' },
  { name: 'Teal', value: '#00ffaa' },
  { name: 'Red', value: '#ff3333' },
  { name: 'Green', value: '#33ff33' },
  { name: 'Blue', value: '#3366ff' },
  { name: 'Pink', value: '#ff66aa' },
];

// Generate utility CSS classes for animations
export function generateUtilityClasses(): string {
  return ANIMATIONS.map(a => `
.word.${a.cssClass} .letter.revealed {
  animation: ${a.name.replace(' ', '')} ${a.defaultDuration} ${a.defaultTiming};
}
`).join('\n');
}

// Letter-by-letter base styles (shared)
export const BASE_LETTER_STYLES = `
.letter {
  display: inline-block;
  opacity: 0;
  transform: translateY(8px);
  transition: opacity 0.08s ease-out, transform 0.08s ease-out, color 0.15s ease-out;
  will-change: opacity, transform, color;
}

.letter.revealed {
  opacity: 1;
  transform: translateY(0);
}

.word {
  display: inline-flex;
  white-space: nowrap;
  will-change: transform, opacity, color;
}

.lyric-line {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 0.15em;
  line-height: 1.6;
  font-size: clamp(28px, 5vw, 48px);
  font-weight: 500;
  letter-spacing: 0.01em;
  min-height: 1.6em;
}

.lyric-line.prev { opacity: 0.35; color: var(--muted); pointer-events: none; }
.lyric-line.next { opacity: 0.25; color: var(--muted); pointer-events: none; }
`;

// Full animation CSS bundle
export const FULL_ANIMATION_CSS = `
${BASE_LETTER_STYLES}
${generateAnimationCSS()}
${generateUtilityClasses()}
`;

// Wave animation needs per-letter delay
export const WAVE_LETTER_STYLE = `
.word.anim-wave .letter.revealed {
  animation: wave 1s ease-in-out infinite;
}
.word.anim-wave .letter:nth-child(1) { animation-delay: 0ms; }
.word.anim-wave .letter:nth-child(2) { animation-delay: 50ms; }
.word.anim-wave .letter:nth-child(3) { animation-delay: 100ms; }
.word.anim-wave .letter:nth-child(4) { animation-delay: 150ms; }
.word.anim-wave .letter:nth-child(5) { animation-delay: 200ms; }
.word.anim-wave .letter:nth-child(6) { animation-delay: 250ms; }
.word.anim-wave .letter:nth-child(7) { animation-delay: 300ms; }
.word.anim-wave .letter:nth-child(8) { animation-delay: 350ms; }
.word.anim-wave .letter:nth-child(9) { animation-delay: 400ms; }
.word.anim-wave .letter:nth-child(10) { animation-delay: 450ms; }
`;