import { Config } from "./config.js";
import { SettingsManager, Settings, PackageSource } from "./package-manager.js";

export class VimaiSettingsAdapter implements SettingsManager {
    constructor(private config: Config) {}

    getGlobalSettings(): Settings {
        return {
            packages: this.config.packages as PackageSource[],
            extensions: [],
            skills: [],
            prompts: [],
            themes: []
        };
    }

    getProjectSettings(): Settings {
        return {
            packages: [],
            extensions: [],
            skills: [],
            prompts: [],
            themes: []
        };
    }

    setPackages(packages: PackageSource[]): void {
        // Not implemented for runtime edits yet
    }

    setProjectPackages(packages: PackageSource[]): void {
        // Not implemented for runtime edits yet
    }

    getNpmCommand(): string | undefined {
        return "npm";
    }
}
