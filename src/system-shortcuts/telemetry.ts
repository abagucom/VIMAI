import type { SettingsManager } from "../system-settings/settings-manager.js";

export function isInstallTelemetryEnabled(settingsManager?: SettingsManager): boolean {
	if (!settingsManager) return true;
	return settingsManager.getEnableInstallTelemetry();
}
