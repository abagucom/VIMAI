import type { SettingsManager } from "../system-core9/settings-manager.js";

export function isInstallTelemetryEnabled(settingsManager?: SettingsManager): boolean {
	if (!settingsManager) return true;
	return settingsManager.getEnableInstallTelemetry();
}
