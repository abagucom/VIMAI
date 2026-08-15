/**
 * One-time migrations that run on startup.
 */

import { migrateAuthToAuthJson } from "./auth.ts";
import { migrateExtensionSystem } from "./extensions.ts";
import {
	migrateKeybindingsConfigFile,
	migrateSessionsFromAgentRoot,
	migrateToolsToBin,
} from "./tools-and-sessions.ts";

export { migrateAuthToAuthJson } from "./auth.ts";
export { migrateExtensionSystem, showDeprecationWarnings } from "./extensions.ts";
export {
	migrateKeybindingsConfigFile,
	migrateSessionsFromAgentRoot,
	migrateToolsToBin,
} from "./tools-and-sessions.ts";

/**
 * Run all migrations. Called once on startup.
 *
 * @returns Object with migration results and deprecation warnings
 */
export function runMigrations(cwd: string): {
	migratedAuthProviders: string[];
	deprecationWarnings: string[];
} {
	const migratedAuthProviders = migrateAuthToAuthJson();
	migrateSessionsFromAgentRoot();
	migrateToolsToBin();
	migrateKeybindingsConfigFile();
	const deprecationWarnings = migrateExtensionSystem(cwd);
	return { migratedAuthProviders, deprecationWarnings };
}
