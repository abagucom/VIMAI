export class NavigationService {
    private cursorCol: number = 0;
    private scroll: number = 0;

    getCursorCol(): number { return this.cursorCol; }
    getScroll(): number { return this.scroll; }

    moveCursorLeft() {
        this.cursorCol = Math.max(0, this.cursorCol - 1);
    }

    moveCursorRight(len: number) {
        this.cursorCol = Math.min(len, this.cursorCol + 1);
    }

    resetCursor(len: number) {
        this.cursorCol = len;
    }

    updateScroll(totalLines: number, height: number) {
        // Sticky bottom logic or manual scrolling logic would go here
        // For now, just keep it simple
        const maxScroll = Math.max(0, totalLines - height);
        this.scroll = maxScroll; 
    }
}
