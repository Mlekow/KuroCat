import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { KuroCatEngine } from './catEngine';
import type { CatSkinConfig } from './catSkins';

const canvas = document.querySelector<HTMLCanvasElement>('#second-cat')!;
const cat = new KuroCatEngine(canvas);
cat.setCatAppearance('ragdoll');
cat.setFpsCap(30);
// Visual reactions only: never show typed characters or start another input hook.
cat.showKeyBubbles = false;
cat.setEyeGazeMode('window');

type VisualInput =
  | { kind: 'keyDown'; vk: number; repeat: boolean }
  | { kind: 'keyUp'; vk: number }
  | { kind: 'mouseMove'; x: number; y: number; nx: number; ny: number }
  | { kind: 'mouseDown' | 'mouseUp'; button: string }
  | { kind: 'mouseWheel'; delta: number };

// Reuse the existing privacy-filtered desktop input stream; no Agent or OBS subscription.
async function connect(): Promise<void> {
  const win = getCurrentWindow();
  let hasSkinEvent = false;
  let visible: boolean | undefined;
  let ready = false;
  let closed = false;
  let privacy = false;
  let position: { x: number; y: number } | undefined;
  let extent: { width: number; height: number } | undefined;
  let pointer: { x: number; y: number } | undefined;
  let readVersion = 0;
  let refreshScheduled = false;
  const active = () => Boolean(ready && visible && !closed);
  const updateGaze = () => {
    if (!pointer || !position || !extent || !extent.width || !extent.height || !active() || privacy) return;
    const rx = (pointer.x - position.x) / extent.width;
    const ry = (pointer.y - position.y) / extent.height;
    const rect = canvas.getBoundingClientRect();
    const overCat = rx >= 0 && rx <= 1 && ry >= 0 && ry <= 1 &&
      Boolean(cat.hitTestCatZoneAtClientPoint(rect.left + rx * rect.width, rect.top + ry * rect.height));
    cat.onWindowCursor(Math.max(-8, Math.min(9, rx)), Math.max(-8, Math.min(9, ry)), overCat);
  };
  const refreshBounds = () => {
    // Get inner bounds in physical pixels, matching the native mouse coordinates.
    // Coalesce move/resize notifications and discard stale replies across DPI changes.
    if (refreshScheduled) return;
    refreshScheduled = true;
    ++readVersion;
    requestAnimationFrame(() => {
      refreshScheduled = false;
      const version = readVersion;
      void Promise.all([win.innerPosition(), win.innerSize()]).then(([p, s]) => {
        if (version !== readVersion || closed) return;
        position = p;
        extent = s;
        updateGaze();
      }).catch(console.warn);
    });
  };
  const clearButtons = () => {
    for (const button of ['left', 'right', 'middle']) cat.onMouseUp(button);
  };
  const syncVisibility = () => {
    if (active()) {
      cat.setPrivacyMode(privacy);
      cat.start();
      refreshBounds();
    } else {
      pointer = undefined;
      cat.setPrivacyMode(true); // Also clears held keys when the window is hidden.
      clearButtons();
      cat.stop();
    }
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
    listen<boolean>('kuro-privacy', ({ payload }) => {
      privacy = payload;
      if (!active()) return;
      cat.setPrivacyMode(privacy);
      if (privacy) { pointer = undefined; clearButtons(); }
    }),
    listen<VisualInput>('kuro-input', ({ payload: p }) => {
      if (!active() || privacy) return;
      switch (p.kind) {
        case 'keyDown': cat.onKeyDown(p.vk, p.repeat); break;
        case 'keyUp': cat.onKeyUp(p.vk); break;
        case 'mouseDown': cat.onMouseDown(p.button); break;
        case 'mouseUp': cat.onMouseUp(p.button); break;
        case 'mouseWheel': cat.onMouseWheel(p.delta); break;
        case 'mouseMove':
          if (Number.isFinite(p.nx) && Number.isFinite(p.ny)) cat.onGlobalMouseMove(p.nx, p.ny);
          if (Number.isFinite(p.x) && Number.isFinite(p.y)) {
            pointer = { x: p.x, y: p.y };
            updateGaze();
          }
          break;
      }
    }),
    win.onMoved(refreshBounds),
    win.onResized(refreshBounds),
    win.onScaleChanged(refreshBounds),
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
