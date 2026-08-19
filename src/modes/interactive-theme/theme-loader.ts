import * as fs from "node:fs";
import * as path from "node:path";
import { type TLocalizedValidationError } from "@earendil-works/vimai-ai";

import { getCustomThemesDir, getThemesDir } from "../../app/app-entry/config.js";
import { resolveThemeColors } from "../../interactive-selectors-settings/theme-color-utils.js";
import { Theme } from "./theme-class.js";
import { validateThemeJson } from "./theme-types.js";
import type { ColorMode, ColorValue, ThemeBg, ThemeColor, ThemeInfo, ThemeJson } from "./theme-types.js";

let BUILTIN_THEMES: Record<string, ThemeJson> | undefined;
const registeredThemes = new Map<string, Theme>();

export function setRegisteredThemes(themes: Theme[]): void {
	registeredThemes.clear();
	for (const theme of themes) {
		if (theme.name) {
			registeredThemes.set(theme.name, theme);
		}
	}
}

const DEFAULT_DARK_THEME_JSON: ThemeJson = {
	name: "dark",
	colors: {
		text: "white",
		dim: "grey",
		highlight: "cyan",
		accent: "blue",
		primary: "blue",
		success: "green",
		warning: "yellow",
		error: "red",
		info: "cyan",
		selectedBg: "yellow",
		selectedFg: "black",
		border: "white",
	} as any,
};

export function getBuiltinThemes(): Record<string, ThemeJson> {
	if (!BUILTIN_THEMES) {
		try {
			const themesDir = getThemesDir();
			const darkPath = path.join(themesDir, "dark.json");
			const lightPath = path.join(themesDir, "light.json");
			if (fs.existsSync(darkPath) && fs.existsSync(lightPath)) {
				BUILTIN_THEMES = {
					dark: JSON.parse(fs.readFileSync(darkPath, "utf-8")) as ThemeJson,
					light: JSON.parse(fs.readFileSync(lightPath, "utf-8")) as ThemeJson,
				};
			} else {
				BUILTIN_THEMES = {
					dark: DEFAULT_DARK_THEME_JSON,
					light: DEFAULT_DARK_THEME_JSON,
				};
			}
		} catch {
			BUILTIN_THEMES = {
				dark: DEFAULT_DARK_THEME_JSON,
				light: DEFAULT_DARK_THEME_JSON,
			};
		}
	}
	return BUILTIN_THEMES;
}

export function getAvailableThemes(): string[] {
	return getAvailableThemesWithPaths().map(({ name }) => name);
}

export function getAvailableThemesWithPaths(): ThemeInfo[] {
	const themesDir = getThemesDir();
	const result: ThemeInfo[] = [];
	const seen = new Set<string>();
	const addTheme = (themeInfo: ThemeInfo) => {
		if (seen.has(themeInfo.name)) return;
		seen.add(themeInfo.name);
		result.push(themeInfo);
	};

	for (const name of Object.keys(getBuiltinThemes())) {
		addTheme({ name, path: path.join(themesDir, `${name}.json`), isBuiltin: true });
	}

	for (const themeInfo of getCustomThemeInfos()) {
		addTheme(themeInfo);
	}

	for (const [name, theme] of registeredThemes.entries()) {
		addTheme({ name, path: theme.sourcePath, isBuiltin: false });
	}

	return result.sort((a, b) => a.name.localeCompare(b.name));
}

function getCustomThemeInfos(): ThemeInfo[] {
	const customThemesDir = getCustomThemesDir();
	const result: ThemeInfo[] = [];
	if (!fs.existsSync(customThemesDir)) return result;

	for (const file of fs.readdirSync(customThemesDir)) {
		if (!file.endsWith(".json")) continue;
		const themePath = path.join(customThemesDir, file);
		try {
			const customTheme = loadThemeFromPath(themePath);
			if (customTheme.name) {
				result.push({ name: customTheme.name, path: themePath, isBuiltin: false });
			}
		} catch {
			// Ignore invalid
		}
	}
	return result;
}

export function parseThemeJson(label: string, json: unknown): ThemeJson {
	if (!validateThemeJson.Check(json)) {
		const errors = Array.from(validateThemeJson.Errors(json)) as TLocalizedValidationError[];
		const missingColors = new Set<string>();
		const otherErrors: string[] = [];

		for (const error of errors) {
			if (error.keyword === "required" && error.instancePath === "/colors") {
				const requiredProperties = (error.params as { requiredProperties?: string[] }).requiredProperties;
				for (const requiredProperty of requiredProperties ?? []) {
					missingColors.add(requiredProperty);
				}
				continue;
			}
			const p = error.instancePath || "/";
			otherErrors.push(`  - ${p}: ${error.message}`);
		}

		let errorMessage = `Invalid theme "${label}":\n`;
		if (missingColors.size > 0) {
			errorMessage += "\nMissing required color tokens:\n";
			errorMessage += Array.from(missingColors).sort().map((c) => `  - ${c}`).join("\n");
		}
		if (otherErrors.length > 0) {
			errorMessage += `\n\nOther errors:\n${otherErrors.join("\n")}`;
		}
		throw new Error(errorMessage);
	}
	return json as ThemeJson;
}

export function parseThemeJsonContent(label: string, content: string): ThemeJson {
	let json: unknown;
	try {
		json = JSON.parse(content);
	} catch (error) {
		throw new Error(`Failed to parse theme ${label}: ${error}`);
	}
	return parseThemeJson(label, json);
}

export function loadThemeJson(name: string): ThemeJson {
	const builtinThemes = getBuiltinThemes();
	if (name in builtinThemes) return builtinThemes[name];
	const registeredTheme = registeredThemes.get(name);
	if (registeredTheme?.sourcePath) {
		const content = fs.readFileSync(registeredTheme.sourcePath, "utf-8");
		return parseThemeJsonContent(registeredTheme.sourcePath, content);
	}
	if (registeredTheme) {
		throw new Error(`Theme "${name}" does not have a source path for export`);
	}
	const customThemesDir = getCustomThemesDir();
	const themePath = path.join(customThemesDir, `${name}.json`);
	if (!fs.existsSync(themePath)) {
		throw new Error(`Theme not found: ${name}`);
	}
	const content = fs.readFileSync(themePath, "utf-8");
	return parseThemeJsonContent(name, content);
}

export function createTheme(themeJson: ThemeJson, mode?: ColorMode, sourcePath?: string): Theme {
	const colorMode = mode ?? (process.env.COLORTERM === "truecolor" || process.env.COLORTERM === "24bit" ? "truecolor" : "256color");
	const resolvedColors = resolveThemeColors(themeJson.colors as unknown as Record<string, ColorValue>, themeJson.vars, colorMode);
	const fgColors: Record<ThemeColor, string | number> = {} as Record<ThemeColor, string | number>;
	const bgColors: Record<ThemeBg, string | number> = {} as Record<ThemeBg, string | number>;
	const bgColorKeys = new Set<string>([
		"selectedBg",
		"userMessageBg",
		"customMessageBg",
		"toolPendingBg",
		"toolSuccessBg",
		"toolErrorBg",
	]);

	for (const [key, value] of Object.entries(resolvedColors)) {
		if (bgColorKeys.has(key)) {
			bgColors[key as ThemeBg] = value;
		} else {
			fgColors[key as ThemeColor] = value;
		}
	}
	return new Theme(fgColors, bgColors, colorMode, {
		name: themeJson.name,
		sourcePath,
	});
}

export function loadThemeFromPath(themePath: string, mode?: ColorMode): Theme {
	const content = fs.readFileSync(themePath, "utf-8");
	const themeJson = parseThemeJsonContent(themePath, content);
	return createTheme(themeJson, mode, themePath);
}

export function loadTheme(name: string, mode?: ColorMode): Theme {
	const registeredTheme = registeredThemes.get(name);
	if (registeredTheme) return registeredTheme;
	const themeJson = loadThemeJson(name);
	return createTheme(themeJson, mode);
}

export function getThemeByName(name: string): Theme | undefined {
	try {
		return loadTheme(name);
	} catch {
		return undefined;
	}
}
