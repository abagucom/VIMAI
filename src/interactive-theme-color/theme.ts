import * as fs from "node:fs";
import * as path from "node:path";
import { getCustomThemesDir } from "../app/app-entry/config.js";
import { closeWatcher, watchWithErrorHandler } from "../utils/fs/fs-watch.js";
import { Theme } from "../modes/interactive-theme/theme-class.js";
import { getDefaultTheme } from "../interactive-selectors-settings/theme-terminal.js";
import { loadTheme, loadThemeFromPath } from "../modes/interactive-theme/theme-loader.js";

export * from "../modes/interactive-theme/theme-types.js";
export * from "../interactive-selectors-settings/theme-color-utils.js";
export * from "../modes/interactive-theme/theme-class.js";
export * from "../modes/interactive-theme/theme-loader.js";
export * from "../interactive-selectors-settings/theme-terminal.js";
export * from "./theme-tui.js";

const THEME_KEY = Symbol.for("@earendil-works/vimai-coding-agent:theme");
const THEME_KEY_OLD = Symbol.for("@mariozechner/vimai-coding-agent:theme");

export const theme: Theme = new Proxy({} as Theme, {
	get(_target, prop) {
		let t = (globalThis as Record<symbol, Theme>)[THEME_KEY];
		if (!t) {
			try {
				initTheme("dark");
				t = (globalThis as Record<symbol, Theme>)[THEME_KEY];
			} catch {
				// Ignore
			}
		}
		if (!t) {
			t = new Theme({} as any, {} as any, "truecolor", { name: "dark" });
			setGlobalTheme(t);
		}
		return (t as unknown as Record<string | symbol, unknown>)[prop];
	},
});

function setGlobalTheme(t: Theme): void {
	(globalThis as Record<symbol, Theme>)[THEME_KEY] = t;
	(globalThis as Record<symbol, Theme>)[THEME_KEY_OLD] = t;
}

let currentThemeName: string | undefined;
let themeWatcher: fs.FSWatcher | undefined;
let themeReloadTimer: NodeJS.Timeout | undefined;
let onThemeChangeCallback: (() => void) | undefined;

export function initTheme(themeName?: string, enableWatcher: boolean = false): void {
	const name = themeName ?? getDefaultTheme();
	currentThemeName = name;
	try {
		setGlobalTheme(loadTheme(name));
		if (enableWatcher) {
			startThemeWatcher();
		}
	} catch {
		currentThemeName = "dark";
		setGlobalTheme(loadTheme("dark"));
	}
}

export function setTheme(name: string, enableWatcher: boolean = false): { success: boolean; error?: string } {
	currentThemeName = name;
	try {
		setGlobalTheme(loadTheme(name));
		if (enableWatcher) {
			startThemeWatcher();
		}
		if (onThemeChangeCallback) {
			onThemeChangeCallback();
		}
		return { success: true };
	} catch (error) {
		currentThemeName = "dark";
		setGlobalTheme(loadTheme("dark"));
		return {
			success: false,
			error: error instanceof Error ? error.message : String(error),
		};
	}
}

export function setThemeInstance(themeInstance: Theme): void {
	setGlobalTheme(themeInstance);
	currentThemeName = "<in-memory>";
	stopThemeWatcher();
	if (onThemeChangeCallback) {
		onThemeChangeCallback();
	}
}

export function onThemeChange(callback: () => void): void {
	onThemeChangeCallback = callback;
}

function startThemeWatcher(): void {
	stopThemeWatcher();

	if (!currentThemeName || currentThemeName === "dark" || currentThemeName === "light") {
		return;
	}

	const customThemesDir = getCustomThemesDir();
	const watchedThemeName = currentThemeName;
	const watchedFileName = `${watchedThemeName}.json`;
	const themeFile = path.join(customThemesDir, watchedFileName);

	if (!fs.existsSync(themeFile)) {
		return;
	}

	const scheduleReload = () => {
		if (themeReloadTimer) {
			clearTimeout(themeReloadTimer);
		}
		themeReloadTimer = setTimeout(() => {
			themeReloadTimer = undefined;

			if (currentThemeName !== watchedThemeName) {
				return;
			}

			if (!fs.existsSync(themeFile)) {
				return;
			}

			try {
				const reloadedTheme = loadThemeFromPath(themeFile);
				setGlobalTheme(reloadedTheme);
				if (onThemeChangeCallback) {
					onThemeChangeCallback();
				}
			} catch {
				// Ignore
			}
		}, 100);
	};

	themeWatcher =
		watchWithErrorHandler(
			customThemesDir,
			(_eventType, filename) => {
				if (currentThemeName !== watchedThemeName) {
					return;
				}
				if (!filename) {
					scheduleReload();
					return;
				}
				if (filename !== watchedFileName) {
					return;
				}
				scheduleReload();
			},
			() => {
				closeWatcher(themeWatcher);
				themeWatcher = undefined;
			},
		) ?? undefined;
}

export function stopThemeWatcher(): void {
	if (themeReloadTimer) {
		clearTimeout(themeReloadTimer);
		themeReloadTimer = undefined;
	}
	closeWatcher(themeWatcher);
	themeWatcher = undefined;
}
