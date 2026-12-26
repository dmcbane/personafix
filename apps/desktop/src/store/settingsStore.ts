import { create } from "zustand";
import { persist } from "zustand/middleware";

export type Theme =
  | "cyber"
  | "high-contrast"
  | "deuteranopia"
  | "tritanopia"
  | "light";

export type AppFont = "mono" | "sans" | "opendyslexic";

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
  font: AppFont;
  fontSize: FontSize;
  /** "en" or one of lang/languages.json. */
  language: string;
  /** For character sheets. */
  paper: Paper;
  /** Where the player keeps own sheets. */
  sheetFolder: string | null;
  setTheme: (theme: Theme) => void;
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
      font: "mono",
      fontSize: "md",
      language: "en",
      paper: /^en-(US|CA)$/.test(navigator.language) ? "letter" : "a4",
      sheetFolder: null,
      setTheme: (theme) => set({ theme }),
      setFont: (font) => set({ font }),
      setFontSize: (fontSize) => set({ fontSize }),
      setLanguage: (language) => set({ language }),
      setPaper: (paper) => set({ paper }),
      setSheetFolder: (sheetFolder) => set({ sheetFolder }),
    }),
    { name: "personafix-settings" },
  ),
);
