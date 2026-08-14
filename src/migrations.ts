/**
 * One-time migrations that run on startup.
 */

import { migrateAuthToAuthJson } from "./migrations/auth.js";
import { migrateExtensionSystem } from "./migrations/extensions.js";
import {
	migrateKeybindingsConfigFile,
	migrateSessionsFromAgentRoot,
	migrateToolsToBin,
} from "./migrations/tools-and-sessions.js";

export { migrateAuthToAuthJson } from "./migrations/auth.js";
export { migrateExtensionSystem, showDeprecationWarnings } from "./migrations/extensions.js";
export {
	migrateKeybindingsConfigFile,
	migrateSessionsFromAgentRoot,
	migrateToolsToBin,
} from "./migrations/tools-and-sessions.js";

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
