import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import * as fs from 'fs-extra';
import * as path from 'path';
import * as os from 'os';
import { InstructionService } from '../../../../plugins/aicoder/services/instruction.service.js';

describe('InstructionService', () => {
    let tempDir: string;
    let service: InstructionService;

    beforeEach(async () => {
        tempDir = path.join(os.tmpdir(), `vimai-test-${Math.random().toString(36).slice(2)}`);
        await fs.ensureDir(tempDir);
        service = new InstructionService();
    });

    afterEach(async () => {
        await fs.remove(tempDir);
    });

    it('should load repository instructions', async () => {
        const githubDir = path.join(tempDir, '.github');
        await fs.ensureDir(githubDir);
        await fs.writeFile(path.join(githubDir, 'copilot-instructions.md'), 'Global instructions');

        const result = await service.loadInstructions(tempDir, []);
        expect(result).toContain('Global instructions');
        expect(result).toContain('.github/copilot-instructions.md');
    });

    it('should load path-specific instructions matching context paths', async () => {
        const promptsDir = path.join(tempDir, '.github', 'prompts');
        await fs.ensureDir(promptsDir);

        await fs.writeFile(path.join(promptsDir, 'typescript.prompt.md'), `---
applyTo:
  - "**/*.ts"
---
TypeScript specific logic`);

        await fs.writeFile(path.join(promptsDir, 'markdown.prompt.md'), `---
applyTo:
    - "**/*.md"
---
Markdown specific logic`);

        // Case 1: TS file in context
        const resultTS = await service.loadInstructions(tempDir, ['src/main.ts']);
        expect(resultTS).toContain('TypeScript specific logic');
        expect(resultTS).not.toContain('Markdown specific logic');

        // Case 2: Markdown file in context
        const resultMarkdown = await service.loadInstructions(tempDir, ['docs/readme.md']);
        expect(resultMarkdown).not.toContain('TypeScript specific logic');
        expect(resultMarkdown).toContain('Markdown specific logic');
    });

    it('should respect excludeAgents in frontmatter', async () => {
        const promptsDir = path.join(tempDir, '.github', 'prompts');
        await fs.ensureDir(promptsDir);

        await fs.writeFile(path.join(promptsDir, 'test.prompt.md'), `---
excludeAgents:
  - aicoder
---
Should be excluded`);

        const result = await service.loadInstructions(tempDir, ['test.txt']);
        expect(result).not.toContain('Should be excluded');
    });

    it('should discover instruction root in parent directories', async () => {
        const rootDir = path.join(tempDir, 'root');
        const subDir = path.join(rootDir, 'sub', 'deep');

        await fs.ensureDir(path.join(rootDir, '.git'));
        await fs.ensureDir(path.join(rootDir, '.github'));
        await fs.writeFile(path.join(rootDir, '.github', 'copilot-instructions.md'), 'Root instructions');
        await fs.ensureDir(subDir);

        // Load from a deep subdirectory
        const result = await service.loadInstructions(subDir, []);
        expect(result).toContain('Root instructions');
    });

    it('should discover AGENTS.md in parent directories', async () => {
        const rootDir = path.join(tempDir, 'root');
        const subDir = path.join(rootDir, 'sub', 'deep');
        
        await fs.ensureDir(subDir);
        await fs.writeFile(path.join(rootDir, 'AGENTS.md'), 'Root agents instructions');
        await fs.writeFile(path.join(subDir, 'CLAUDE.md'), 'Deep claude instructions');
        
        const result = await service.loadInstructions(subDir, []);
        expect(result).toContain('Root agents instructions');
        expect(result).toContain('Deep claude instructions');
    });
});
