import type { CatNameTagMap } from './catNameTag';
import type { KeyboardLayoutId } from './keyboardLayout';
import { createEmptyLoadout, type AccessoryLoadout, type WardrobeState } from './wardrobeTypes';

export interface CompanionWardrobeLoadout {
  accessories: AccessoryLoadout;
  assetOwnerId: string | null;
}

export function companionWardrobeState(
  shared: WardrobeState, profile: CompanionProfile | undefined | null, skin: string, mode: '2d' | '3d',
): WardrobeState {
  const key = `${mode}:${skin}`;
  const explicit = profile?.wardrobeLoadouts?.[key];
  const imported = shared.importedSkins.find((s) => s.id === skin);
  const accessories = explicit ? { ...explicit.accessories }
    : { ...(imported?.accessories ?? shared.skinAccessories?.[key] ?? createEmptyLoadout()) };
  // A library preset may include mutable gear from the main cat. Until this
  // cat explicitly equips an item, don't inherit that community slot.
  if (!explicit) {
    delete accessories.communitySlotMeta;
    delete accessories.communitySlotAccessories;
  }
  return {
    ...shared,
    activeAccessories: accessories,
    activeAssetSkinId: explicit ? explicit.assetOwnerId : imported?.id ?? shared.skinAssetOwners?.[key] ?? null,
  };
}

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
  wardrobeLoadouts?: Record<string, CompanionWardrobeLoadout>;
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
  };
}
