import { create } from "zustand";
import { persist } from "zustand/middleware";
import { type AppFont, chosen, type OwnTheme, type Theme } from "../themes";

export type Paper = "a4" | "letter";

export type FontSize = "sm" | "md" | "lg" | "xl";

export const FONT_SIZE_PX: Record<FontSize, string> = {
  sm: "13px",
  md: "15px",
  lg: "17px",
  xl: "20px",
};

interface SettingsState {
  theme: Theme;
  /** The themes somebody made. */
  own: OwnTheme[];
  font: AppFont;
  fontSize: FontSize;
  /** "en" or one of lang/languages.json. */
  language: string;
  /** For character sheets. */
  paper: Paper;
  /** Where the player keeps own sheets. */
  sheetFolder: string | null;
  setThemes: (change: { theme?: Theme; own?: OwnTheme[] }) => void;
  setFont: (font: AppFont) => void;
  setFontSize: (size: FontSize) => void;
  setLanguage: (language: string) => void;
  setPaper: (paper: Paper) => void;
  setSheetFolder: (folder: string | null) => void;
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      theme: "cyber",
      own: [],
      font: "mono",
      fontSize: "md",
      language: "en",
      paper: /^en-(US|CA)$/.test(navigator.language) ? "letter" : "a4",
      sheetFolder: null,
      setThemes: (change) => set(change),
      setFont: (font) => set({ font }),
      setFontSize: (fontSize) => set({ fontSize }),
      setLanguage: (language) => set({ language }),
      setPaper: (paper) => set({ paper }),
      setSheetFolder: (sheetFolder) => set({ sheetFolder }),
    }),
    {
      name: "personafix-settings",
      merge: (kept, now) => ({ ...now, ...(kept as Partial<SettingsState>), ...chosen(kept) }),
    },
  ),
);
