import type { CatNameTagMap } from './catNameTag';
import type { KeyboardLayoutId } from './keyboardLayout';

export interface CompanionProfile {
  id: number;
  skin: string;
  visible: boolean;
  position?: [number, number] | null;
  sizePercent: number;
  keyboardLayout?: KeyboardLayoutId | null;
  renderMode?: '2d' | '3d' | null;
  collarColor?: string | null;
  catNameTags?: CatNameTagMap;
  peekEdge?: 'left' | 'right' | null;
}

/** Only instance fields are overlaid: privacy, pause, and audio policy remain app-wide. */
export function resolveCompanionSettings<T extends {
  catBreed: string; scale: number; keyboardLayout: KeyboardLayoutId; renderMode?: '2d' | '3d';
  collarColor?: string; catNameTags?: CatNameTagMap;
  soundEnabled?: boolean; soundMuted?: boolean; typingSoundEnabled?: boolean; idlePurrEnabled?: boolean;
}>(base: T, profile: CompanionProfile | null): T {
  return {
    ...base,
    catBreed: profile?.skin || 'ragdoll',
    scale: Math.max(0.2, Math.min(1.5, (profile?.sizePercent ?? 100) / 100)),
    keyboardLayout: profile?.keyboardLayout ?? base.keyboardLayout,
    renderMode: profile?.renderMode ?? base.renderMode,
    collarColor: profile?.collarColor ?? base.collarColor,
    catNameTags: profile?.catNameTags ?? {},
    // One set of desktop sounds for the one set of physical inputs.
    soundEnabled: false, soundMuted: true, typingSoundEnabled: false, idlePurrEnabled: false,
  };
}
