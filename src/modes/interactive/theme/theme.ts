export const theme = {};
export type Theme = any;
export function loadThemeFromPath(path: string) { return theme; }
export function getLanguageFromPath(path: string) { return "plaintext"; }
export function highlightCode(code: string, language: string, theme: any) { return code; }
export function getResolvedThemeColors(themeName?: string): Record<string, string> { return {}; }
export function getThemeExportColors(themeName?: string): Record<string, string> { return {}; }
