export interface WrappedTextSegment {
    text: string;
    start: number;
    end: number;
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

            if (currentLine !== '' || wrapped.length === 0 || line === '') {
                wrapped.push(currentLine);
            }
        }

        return wrapped.length > 0 ? wrapped : [''];
    }

    static wrapTextWithOffsets(text: string, width: number): WrappedTextSegment[] {
        if (width <= 0) {
            return [{ text, start: 0, end: text.length }];
        }

        if (text.length === 0) {
            return [{ text: '', start: 0, end: 0 }];
        }

        const wrapped: WrappedTextSegment[] = [];
        let absoluteIndex = 0;
        const sourceLines = text.split('\n');

        sourceLines.forEach((sourceLine, sourceLineIndex) => {
            const chunks = sourceLine.match(/\S+\s*|\s+/g) ?? [''];
            let currentLine = '';
            let currentLength = 0;
            let currentStart = absoluteIndex;
            let lineOffset = 0;

            const pushCurrentLine = (): void => {
                wrapped.push({
                    text: currentLine,
                    start: currentStart,
                    end: currentStart + currentLine.length,
                });
                currentLine = '';
                currentLength = 0;
                currentStart = absoluteIndex + lineOffset;
            };

            for (const chunk of chunks) {
                const chunkLength = chunk.length;
                const chunkStart = absoluteIndex + lineOffset;

                if (currentLength + chunkLength > width) {
                    if (currentLength > 0) {
                        pushCurrentLine();
                    }

                    if (chunkLength > width) {
                        for (const character of chunk) {
                            if (currentLength === 0) {
                                currentStart = absoluteIndex + lineOffset;
                            }

                            if (currentLength === width) {
                                pushCurrentLine();
                            }

                            currentLine += character;
                            currentLength += 1;
                            lineOffset += 1;
                        }

                        if (!currentLine.trim()) {
                            currentLine = '';
                            currentLength = 0;
                            currentStart = absoluteIndex + lineOffset;
                        }
                    } else {
                        currentLine = chunk;
                        currentLength = chunkLength;
                        currentStart = chunkStart;
                        lineOffset += chunkLength;
                    }
                } else {
                    if (currentLength === 0) {
                        currentStart = chunkStart;
                    }

                    currentLine += chunk;
                    currentLength += chunkLength;
                    lineOffset += chunkLength;
                }
            }

            if (currentLine !== '' || wrapped.length === 0 || sourceLine === '') {
                wrapped.push({
                    text: currentLine,
                    start: currentStart,
                    end: currentStart + currentLine.length,
                });
            }

            absoluteIndex += sourceLine.length;
            if (sourceLineIndex < sourceLines.length - 1) {
                absoluteIndex += 1;
            }
        });

        return wrapped.length > 0 ? wrapped : [{ text: '', start: 0, end: 0 }];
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
        const wrapped = this.wrapTextWithOffsets(fullLine, width);
        const absoluteCol = Math.max(0, Math.min(fullLine.length, prefix.length + originalCol));

        for (let index = 0; index < wrapped.length; index += 1) {
            const segment = wrapped[index];
            if (absoluteCol >= segment.start && absoluteCol <= segment.end) {
                return { line: index, col: absoluteCol - segment.start };
            }
        }

        const lastIndex = Math.max(0, wrapped.length - 1);
        const lastSegment = wrapped[lastIndex];
        return { line: lastIndex, col: Math.max(0, Math.min(lastSegment?.text.length || 0, absoluteCol - (lastSegment?.start || 0))) };
    }
}
