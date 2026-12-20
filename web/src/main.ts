import '@fontsource-variable/instrument-sans';
import '@fontsource-variable/bricolage-grotesque';
import '@fontsource-variable/geist-mono';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

// Track keyboard navigation for keyboard-only accent focus rings.
document.documentElement.dataset.keyboard = 'false';
window.addEventListener(
  'keydown',
  (e) => {
    if (
      !e.metaKey &&
      !e.ctrlKey &&
      !e.altKey &&
      (e.key === 'Tab' || e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight')
    ) {
      document.documentElement.dataset.keyboard = 'true';
    }
  },
  { capture: true }
);
const clearKeyboard = () => {
  document.documentElement.dataset.keyboard = 'false';
};
window.addEventListener('pointerdown', clearKeyboard, { capture: true, passive: true });
window.addEventListener('mousedown', clearKeyboard, { capture: true, passive: true });
window.addEventListener('touchstart', clearKeyboard, { capture: true, passive: true });

const target = document.getElementById('app');
if (target) {
  mount(App, { target });
}
