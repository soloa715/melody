// Main Entry Point
import './app.css';
import App from './App.svelte';

// Initialize the app
const app = new App({
  target: document.getElementById('app')!,
});

export default app;

// Handle Tauri events
if (typeof window !== 'undefined') {
  // Listen for window events
  window.addEventListener('keydown', (_e) => {
    // Global shortcuts handled by Tauri plugin
  });

  // Handle unhandled promise rejections
  window.addEventListener('unhandledrejection', (e) => {
    console.error('Unhandled rejection:', e.reason);
  });
}