import { invoke, isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { KuroCatEngine } from './catEngine';
import type { CatSkinConfig } from './catSkins';

const canvas = document.querySelector<HTMLCanvasElement>('#second-cat')!;
const cat = new KuroCatEngine(canvas);
cat.setCatAppearance('ragdoll');
cat.setFpsCap(30);

// No input hook, agent events or OBS subscription. The events target this window only.
async function connect(): Promise<void> {
  const win = getCurrentWindow();
  let hasSkinEvent = false;
  let visible: boolean | undefined;
  let ready = false;
  let closed = false;
  const syncVisibility = () => {
    if (ready && visible && !closed) cat.start();
    else cat.stop();
  };
  const applySkin = (skin: CatSkinConfig | null) => {
    if (skin) cat.setCatAppearance(skin.id, skin);
  };

  window.addEventListener('pagehide', () => { closed = true; cat.stop(); });
  canvas.addEventListener('mousedown', (event) => {
    if (event.button !== 0 || !cat.hitTestCatZoneAtClientPoint(event.clientX, event.clientY)) return;
    event.preventDefault();
    void win.startDragging().catch(console.warn);
  });

  await Promise.all([
    win.listen<CatSkinConfig | null>('kuro-companion-skin', ({ payload }) => {
      hasSkinEvent = true;
      applySkin(payload);
    }),
    win.listen<boolean>('kuro-companion-visibility', ({ payload }) => {
      visible = payload;
      syncVisibility();
    }),
  ]);
  const [skin, initialVisibility] = await Promise.all([
    invoke<CatSkinConfig | null>('get_companion_skin'),
    win.isVisible(),
  ]);
  if (!hasSkinEvent) applySkin(skin);
  visible ??= initialVisibility;
  ready = true;
  syncVisibility();
}

if (isTauri()) void connect().catch(console.error);
else {
  cat.start(); // Smoke-test the renderer without a desktop host.
  window.addEventListener('pagehide', () => cat.stop());
}
