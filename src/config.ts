import { join, dirname } from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

export function getReadmePath() { return ""; }
export function getDocsPath() { return ""; }
export function getExamplesPath() { return ""; }
import * as os from 'os';

export function getAgentDir() { return join(os.homedir(), '.vimai'); }
export function getBinDir() { return join(getAgentDir(), 'bin'); }
export const APP_NAME = "vimai";
export const CONFIG_DIR_NAME = ".vimai";

export function getExportTemplateDir(): string {
    return join(__dirname, "core/export-html");
}
