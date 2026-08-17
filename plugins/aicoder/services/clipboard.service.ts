import { copyToClipboard, readClipboardText } from '../../../src/utils/system/clipboard/clipboard.js';

export class ClipboardService {
    static async writeText(text: string): Promise<void> {
        await copyToClipboard(text);
    }

    static async readText(): Promise<string> {
        return await readClipboardText();
    }
}