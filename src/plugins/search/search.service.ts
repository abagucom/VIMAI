import { SearchMatch } from './search.types.js';
import { SearchEngine } from './search.engine.js';

export class SearchService {
    async executeSearch(cwd: string, query: string, caseSensitive: boolean, wholeWord: boolean): Promise<SearchMatch[]> {
        return SearchEngine.search(cwd, query, {
            caseSensitive,
            wholeWord,
            maxResults: 1000,
            maxFileBytes: 1024 * 1024 // 1MB
        });
    }

    async executeReplace(cwd: string, query: string, replacement: string, caseSensitive: boolean, wholeWord: boolean): Promise<number> {
        return SearchEngine.replace(cwd, query, replacement, {
            caseSensitive,
            wholeWord,
            maxResults: 1000,
            maxFileBytes: 1024 * 1024
        });
    }
}
