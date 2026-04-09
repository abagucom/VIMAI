export class NavigationService {
    private cursorCol: number = 0;
    private cursorRow: number = 0; // 0-based, or -1 for sticky bottom
    private scroll: number = 0;

    getCursorCol(): number { return this.cursorCol; }
    getCursorRow(): number { return this.cursorRow; }
    getScroll(): number { return this.scroll; }

    moveCursorLeft() {
        this.cursorCol = Math.max(0, this.cursorCol - 1);
    }

    moveCursorRight(len: number) {
        this.cursorCol = Math.min(len, this.cursorCol + 1);
    }

    moveCursorVertical(delta: number, totalLines: number, height: number) {
        if (this.cursorRow === -1) { // Sticky bottom
            this.cursorRow = totalLines - 1;
        }
        this.cursorRow = Math.max(0, Math.min(totalLines - 1, this.cursorRow + delta));
        this.updateScroll(totalLines, height);
    }

    resetCursor(col: number, row: number = -1) {
        this.cursorCol = col;
        this.cursorRow = row;
    }

    updateScroll(totalLines: number, height: number) {
        if (this.cursorRow === -1) {
            this.scroll = Math.max(0, totalLines - height);
        } else {
            // Keep cursor in view
            if (this.cursorRow < this.scroll) {
                this.scroll = this.cursorRow;
            } else if (this.cursorRow >= this.scroll + height) {
                this.scroll = this.cursorRow - height + 1;
            }
        }
    }
}
