import * as fs from 'fs/promises';
import * as path from 'path';
import { glob } from 'glob';

export interface InstructionFile {
    relativePath: string;
    content: string;
}

export class InstructionService {
    async loadInstructions(cwd: string, contextPaths: string[]): Promise<string> {
        const repoInstructions = await this.loadRepoInstructions(cwd);
        const pathInstructions = await this.loadPathInstructions(cwd, contextPaths);

        const all = [...repoInstructions, ...pathInstructions];
        if (all.length === 0) return '';

        let output = '### Copilot Instructions\n\n';
        for (const file of all) {
            output += `File: ${file.relativePath}\n---\n${file.content}\n\n`;
        }
        return output;
    }

    private async loadRepoInstructions(cwd: string): Promise<InstructionFile[]> {
        const p = path.join(cwd, '.github', 'copilot-instructions.md');
        try {
            const content = await fs.readFile(p, 'utf-8');
            return [{ relativePath: '.github/copilot-instructions.md', content: content.trim() }];
        } catch {
            return [];
        }
    }

    private async loadPathInstructions(cwd: string, contextPaths: string[]): Promise<InstructionFile[]> {
        // Implementation of pattern matching for .github/prompts/*.prompt.md would go here
        // For now, let's just look for a default one if it exists or mock it
        return [];
    }
}
