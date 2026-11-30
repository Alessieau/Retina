import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import DrawerOverlayApp from './lib/components/DrawerOverlayApp.svelte';

const isDrawerOverlay =
  typeof window !== 'undefined' &&
  new URLSearchParams(window.location.search).get('mode') === 'drawer';

if (isDrawerOverlay && typeof document !== 'undefined') {
  document.documentElement.dataset.overlay = 'true';
}

const app = mount(isDrawerOverlay ? DrawerOverlayApp : App, {
  target: document.getElementById('app')!,
});

export default app;
