import { exec } from 'child_process';
import { promisify } from 'util';
import * as path from 'path';
import { SearchMatch } from './search.types.js';

const execAsync = promisify(exec);

export class SearchService {
    async executeSearch(cwd: string, query: string, caseSensitive: boolean, wholeWord: boolean): Promise<SearchMatch[]> {
        if (!query.trim()) return [];

        let flags = '';
        if (!caseSensitive) flags += '-i ';
        if (wholeWord) flags += '-w ';

        try {
            const { stdout } = await execAsync(`grep -r -n ${flags.trim()} "${query}" .`, { cwd });
            return stdout.split('\n')
                .filter(line => line.trim())
                .map(line => this.parseGrepLine(line, cwd))
                .filter((m): m is SearchMatch => m !== null);
        } catch (e) {
            return [];
        }
    }

    private parseGrepLine(line: string, cwd: string): SearchMatch | null {
        const parts = line.split(':');
        if (parts.length < 3) return null;
        
        const relativePath = parts[0];
        const lineNumber = parseInt(parts[1]);
        const preview = parts.slice(2).join(':').trim();
        
        return {
            path: path.isAbsolute(relativePath) ? relativePath : path.join(cwd, relativePath),
            relative_path: relativePath,
            line_number: lineNumber,
            column: 0,
            preview: preview
        };
    }
}
