import clipboard from 'clipboardy';

export class ClipboardService {
    static writeText(text: string): void {
        clipboard.writeSync(text);
    }

    static readText(): string {
        return clipboard.readSync();
    }
}