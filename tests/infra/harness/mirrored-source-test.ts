import fs from 'node:fs';
import { describe, expect, it } from 'vitest';

const TEST_NAME = 'exists as the mirrored test file';

export function registerMirroredSourceTest(sourcePath: string): void {
    describe(sourcePath, () => {
        it(TEST_NAME, () => {
            expect(fs.existsSync(sourcePath)).toBe(true);
        });
    });
}