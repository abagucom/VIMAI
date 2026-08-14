export const SEARCH_SIDEBAR_PLUGIN_ID = 'search';
export const SIDEBAR_NAV_ORDER = 10;

export const SEARCH_PROMPT_PREFIX = 'search: ';
export const SEARCH_REPLACE_PREFIX = 'replace: ';
export const SEARCH_NO_RESULTS = 'No results';
export const SEARCH_TYPE_TO_SEARCH = 'Type to search...';

export const SEARCH_SELECTED_MARKER = '>';
export const SEARCH_UNSELECTED_MARKER = ' ';

export interface SearchMatch {
    path: string;
    relative_path: string;
    line_number: number;
    column: number;
    preview: string;
}

export const pluginId = 'search';
export const pluginOrder = 30;

export const SEARCH_QUERY_ROW = 0;
export const SEARCH_REPLACE_ROW = 1;
export const SEARCH_WHOLE_WORD_ROW = 2;
export const SEARCH_CASE_SENSITIVE_ROW = 3;
export const SEARCH_PRESERVE_CASE_ROW = 4;
export const SEARCH_RESULT_SUMMARY_ROW = 7;
export const SEARCH_RESULT_START_ROW = 8;
export const SEARCH_RESULT_ROW_HEIGHT = 2;
