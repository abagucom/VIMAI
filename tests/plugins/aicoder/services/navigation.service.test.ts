import { describe, expect, it } from 'vitest';
import { NavigationService } from '../../../../plugins/aicoder/services/navigation.service.js';

describe('NavigationService', () => {
    it('tracks cursor getters and clamps horizontal movement', () => {
        const service = new NavigationService();

        expect(service.getCursorCol()).toBe(0);
        expect(service.getCursorRow()).toBe(0);
        expect(service.getScroll()).toBe(0);

        service.moveCursorLeft();
        expect(service.getCursorCol()).toBe(0);

        service.moveCursorRight(3);
        service.moveCursorRight(3);
        expect(service.getCursorCol()).toBe(2);
    });

    it('moves vertically from sticky bottom and updates scroll', () => {
        const service = new NavigationService();

        service.resetCursor(1, -1);
        service.moveCursorVertical(-1, 10, 4);

        expect(service.getCursorRow()).toBe(8);
        expect(service.getScroll()).toBe(5);
    });

    it('keeps the cursor visible when updating scroll explicitly', () => {
        const service = new NavigationService();

        service.resetCursor(0, 1);
        service.updateScroll(10, 4);
        expect(service.getScroll()).toBe(0);

        service.resetCursor(0, 7);
        service.updateScroll(10, 4);
        expect(service.getScroll()).toBe(4);
    });
});