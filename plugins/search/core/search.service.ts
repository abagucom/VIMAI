import { SearchMatch } from './search.types.js';
import { SearchEngine } from '../engine/search.engine.js';

const SEARCH_MAX_RESULTS = Number.MAX_SAFE_INTEGER;

export class SearchService {
    async executeSearch(cwd: string, query: string, caseSensitive: boolean, wholeWord: boolean): Promise<SearchMatch[]> {
        return SearchEngine.search(cwd, query, {
            caseSensitive,
            wholeWord,
            maxResults: SEARCH_MAX_RESULTS,
            maxFileBytes: 1024 * 1024 // 1MB
        });
    }

    async executeReplace(
        cwd: string,
        query: string,
        replacement: string,
        caseSensitive: boolean,
        wholeWord: boolean,
        preserveCase: boolean,
        targetFiles?: string[]
    ): Promise<number> {
        return SearchEngine.replace(cwd, query, replacement, {
            caseSensitive,
            wholeWord,
            maxResults: SEARCH_MAX_RESULTS,
            maxFileBytes: 1024 * 1024,
            preserveCase,
            targetFiles,
        });
    }
}
