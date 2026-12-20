import '@fontsource-variable/inter';
import '@fontsource-variable/plus-jakarta-sans';
import '@fontsource-variable/jetbrains-mono';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

// Track keyboard navigation for keyboard-only accent focus rings.
window.addEventListener('keydown', (e) => {
  if (e.key === 'Tab' || e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    document.documentElement.dataset.keyboard = 'true';
  }
});
window.addEventListener('pointerdown', () => {
  document.documentElement.dataset.keyboard = 'false';
});

const target = document.getElementById('app');
if (target) {
  mount(App, { target });
}
