export interface SearchMatch {
    path: string;
    relative_path: string;
    line_number: number;
    column: number;
    preview: string;
}

export interface SearchState {
    query: string;
    replacement: string;
    wholeWord: boolean;
    caseSensitive: boolean;
    results: SearchMatch[];
}
