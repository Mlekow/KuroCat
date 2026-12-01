import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { KuroCatEngine } from './catEngine';

const canvas = document.querySelector<HTMLCanvasElement>('#second-cat')!;
const cat = new KuroCatEngine(canvas);
cat.setCatAppearance('ragdoll');
cat.setFpsCap(30);

// This page doesn't subscribe to global input, the agent feed, or OBS. The
// secondary instance only owns its renderer and drag on its own window.
if (isTauri()) {
  const win = getCurrentWindow();
  let receivedVisibility = false;
  const setVisible = (visible: boolean): void => {
    if (visible) cat.start();
    else cat.stop();
  };
  void win.listen<boolean>('kuro-second-cat-visibility', ({ payload }) => {
    receivedVisibility = true;
    setVisible(payload);
  }).then(async () => {
    const visible = await win.isVisible();
    if (!receivedVisibility) setVisible(visible);
  }).catch(console.error);
  canvas.addEventListener('mousedown', (event) => {
    if (event.button !== 0 || !cat.hitTestCatZoneAtClientPoint(event.clientX, event.clientY)) return;
    event.preventDefault();
    void win.startDragging().catch(console.warn);
  });
} else {
  cat.start(); // Allow the visual asset to be smoke-tested in a browser.
}
window.addEventListener('pagehide', () => cat.stop());
