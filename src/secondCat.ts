import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { bindCompanionGesture } from './companionGesture';
import { KuroCatEngine } from './catEngine';
import type { CatSkinConfig } from './catSkins';

const canvas = document.querySelector<HTMLCanvasElement>('#second-cat')!;
const cat = new KuroCatEngine(canvas);
cat.setCatAppearance('ragdoll');
cat.setFpsCap(30);
// Stay fail-closed until the shared bubble and privacy settings are loaded.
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
  let privacy = true;
  let locked = true;
  let privacyVersion = 0;
  let settingsVersion = 0;
  let dragging = false;
  let dragGeneration = 0;
  const endDrag = () => {
    if (!dragging) return;
    ++dragGeneration;
    dragging = false;
    cat.setDragging(false);
  };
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
      cancelGesture();
      endDrag();
      cat.setPrivacyMode(true); // Also clears held keys when the window is hidden.
      clearButtons();
      cat.stop();
    }
  };
  const applySkin = (skin: CatSkinConfig | null) => {
    if (skin) cat.setCatAppearance(skin.id, skin);
  };

  const interactable = () => active() && !locked;
  const cancelGesture = bindCompanionGesture(canvas, {
    canStart: (x, y) => interactable() && !dragging && Boolean(cat.hitTestCatZoneAtClientPoint(x, y)),
    canContinue: interactable,
    tap: (x, y) => { cat.onCatTapAtClientPoint(x, y); },
    drag: () => {
      dragging = true;
      cat.setDragging(true);
      const generation = ++dragGeneration;
      void invoke('start_companion_drag').catch(console.warn).finally(() => {
        if (generation === dragGeneration) endDrag();
      });
    },
  });
  window.addEventListener('pointermove', (event) => { if ((event.buttons & 1) === 0) endDrag(); });
  window.addEventListener('pointerup', (event) => { if (event.button === 0) endDrag(); });
  window.addEventListener('pagehide', () => { closed = true; cancelGesture(); endDrag(); cat.stop(); });
  canvas.addEventListener('contextmenu', (event) => {
    event.preventDefault();
    if (!interactable() || dragging ||
        !cat.hitTestCatZoneAtClientPoint(event.clientX, event.clientY)) return;
    cancelGesture();
    void invoke('open_companion_context_menu').catch(console.warn);
  });

  await Promise.all([
    listen<boolean>('kuro-privacy', ({ payload }) => {
      ++privacyVersion;
      privacy = payload;
      if (!active()) return;
      cat.setPrivacyMode(privacy);
      if (privacy) { pointer = undefined; clearButtons(); endDrag(); }
    }),
    listen<{ showKeyBubbles: boolean; clickThroughLocked: boolean }>('kuro-settings', ({ payload }) => {
      ++settingsVersion;
      cat.showKeyBubbles = payload.showKeyBubbles === true;
      locked = payload.clickThroughLocked === true;
      if (locked) { cancelGesture(); endDrag(); }
    }),
    listen<VisualInput>('kuro-input', ({ payload: p }) => {
      if (p.kind === 'mouseUp' && p.button === 'left') endDrag();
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
  const pv = privacyVersion;
  const sv = settingsVersion;
  const [skin, initialVisibility, interaction] = await Promise.all([
    invoke<CatSkinConfig | null>('get_companion_skin'),
    win.isVisible(),
    invoke<{ showKeyBubbles: boolean; locked: boolean; privacy: boolean } | null>('get_companion_interaction'),
  ]);
  if (interaction && pv === privacyVersion) privacy = interaction.privacy;
  if (interaction && sv === settingsVersion) {
    cat.showKeyBubbles = interaction.showKeyBubbles;
    locked = interaction.locked;
  }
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
