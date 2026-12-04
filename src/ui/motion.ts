/** For motion that script starts; CSS motion is gated in `theme/motion.css`. */
export const motionAllowed = (): boolean =>
  window.matchMedia?.("(prefers-reduced-motion: no-preference)").matches === true;
