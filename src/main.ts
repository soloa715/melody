// Main Entry Point
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';

// Initialize the app (Svelte 5 compatible)
const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;

// Handle Tauri events
if (typeof window !== 'undefined') {
  // Listen for window events
<<<<<<< Updated upstream
  window.addEventListener('keydown', (_e) => {
=======
  window.addEventListener('keydown', () => {
>>>>>>> Stashed changes
    // Global shortcuts handled by Tauri plugin
  });

  // Handle unhandled promise rejections
  window.addEventListener('unhandledrejection', (e) => {
    console.error('Unhandled rejection:', e.reason);
  });
}