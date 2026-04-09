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
        if (text.length === 0) return [''];

        const wrapped: string[] = [];

        for (const line of text.split('\n')) {
            const chunks = line.match(/\S+\s*|\s+/g) ?? [''];
            let currentLine = '';
            let currentLength = 0;

            for (const chunk of chunks) {
                const chunkLength = chunk.length;
                if (currentLength + chunkLength > width) {
                    if (currentLength > 0) {
                        wrapped.push(currentLine);
                        currentLine = '';
                        currentLength = 0;
                    }

                    if (chunkLength > width) {
                        for (const character of chunk) {
                            if (currentLength === width) {
                                wrapped.push(currentLine);
                                currentLine = '';
                                currentLength = 0;
                            }

                            currentLine += character;
                            currentLength += 1;
                        }

                        if (!currentLine.trim()) {
                            currentLine = '';
                            currentLength = 0;
                        }
                    } else {
                        currentLine = chunk;
                        currentLength = chunkLength;
                    }
                } else {
                    currentLine += chunk;
                    currentLength += chunkLength;
                }
            }

            if (currentLine || wrapped.length === 0) {
                wrapped.push(currentLine);
            }
        }

        return wrapped.length > 0 ? wrapped : [''];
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
        }

        return { line: Math.max(0, wrapped.length - 1), col: wrapped[wrapped.length - 1]?.length || 0 };
    }
}
