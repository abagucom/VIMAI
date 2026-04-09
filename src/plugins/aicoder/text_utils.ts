export interface WrappedLine {
    text: string;
    originalLineIndex: number;
}

export class TextUtils {
    /**
     * Simple character-based wrapping for terminal narrow columns.
     * Preserves existing newlines and breaks long lines.
     */
    static wrapText(text: string, width: number): string[] {
        if (width <= 0) return [text];
        
        const lines = text.split('\n');
        const wrapped: string[] = [];

        for (const line of lines) {
            if (line.length === 0) {
                wrapped.push('');
                continue;
            }

            let remaining = line;
            while (remaining.length > 0) {
                if (remaining.length <= width) {
                    wrapped.push(remaining);
                    break;
                }

                // Try to find last space within width
                let breakIdx = remaining.lastIndexOf(' ', width);
                if (breakIdx === -1 || breakIdx === 0) {
                    // Force break at width
                    breakIdx = width;
                }

                wrapped.push(remaining.substring(0, breakIdx).trimEnd());
                remaining = remaining.substring(breakIdx).trimStart();
            }
        }

        return wrapped;
    }

    /**
     * Map a cursor position in the original text to a position in wrapped lines.
     */
    static getWrappedCursor(
        text: string, 
        originalCol: number, 
        width: number, 
        prefix: string = ''
    ): { line: number; col: number } {
        const fullLine = prefix + text;
        const wrapped = this.wrapText(fullLine, width);
        
        const absoluteCol = prefix.length + originalCol;
        
        let consumed = 0;
        for (let i = 0; i < wrapped.length; i++) {
            const lineLen = wrapped[i].length;
            if (absoluteCol <= consumed + lineLen) {
                return { line: i, col: absoluteCol - consumed };
            }
            consumed += lineLen;
            // Accounting for the fact that we stripped spaces in wrapText if it was a break
            // This is a simplification. The Rust logic was more robust.
        }
        
        return { line: Math.max(0, wrapped.length - 1), col: wrapped[wrapped.length - 1]?.length || 0 };
    }
}
