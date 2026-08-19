import * as path from 'path';
import { ExplorerEntry } from '../plugin-explorer/explorer.types.js';
import * as constants from '../plugin-explorer/explorer.constants.js';

const DIRECTORY_EXPANDED_PREFIX = 'v ';
const DIRECTORY_COLLAPSED_PREFIX = '> ';
const ENTRY_INDENT = '  ';
const ENTRY_SEPARATOR = ' ';
const FILE_PREFIX = '  ';
const GREEN_TAG_CLOSE = '{/green-fg}';
const GREEN_TAG_OPEN = '{green-fg}';

export class ExplorerViewBuilder {
    static renderLines(items: ExplorerEntry[], selectedIndex: number, expanded: Set<string>): string[] {
        return items.map((item, i) => {
            const gitMarker = this.renderGitMarker(item.gitStatus);
            const gitSegment = gitMarker === constants.EXPLORER_GIT_EMPTY_MARKER
                ? ''
                : `${gitMarker}${ENTRY_SEPARATOR}`;
            const indent = ENTRY_INDENT.repeat(item.depth);
            const marker = i === selectedIndex ? constants.EXPLORER_SELECTED_MARKER : constants.EXPLORER_UNSELECTED_MARKER;
            const prefix = item.isDir
                ? (expanded.has(item.path) ? DIRECTORY_EXPANDED_PREFIX : DIRECTORY_COLLAPSED_PREFIX)
                : FILE_PREFIX;
            const name = path.basename(item.path);
            return `${marker}${ENTRY_SEPARATOR}${gitSegment}${indent}${prefix}${name}`;
        });
    }

    static renderActionLines(labels: string[], selectedIndex: number): string[] {
        return labels.map((label, index) => {
            const marker = index === selectedIndex ? constants.EXPLORER_SELECTED_MARKER : constants.EXPLORER_UNSELECTED_MARKER;
            return `${marker}${ENTRY_SEPARATOR}${label}`;
        });
    }

    private static renderGitMarker(gitStatus: ExplorerEntry['gitStatus']): string {
        switch (gitStatus) {
            case 'staged-added':
                return `${GREEN_TAG_OPEN}${constants.EXPLORER_GIT_STAGED_ADDED_MARKER}${GREEN_TAG_CLOSE}`;
            case 'staged-updated':
                return `${GREEN_TAG_OPEN}${constants.EXPLORER_GIT_STAGED_UPDATED_MARKER}${GREEN_TAG_CLOSE}`;
            case 'modified':
                return `${GREEN_TAG_OPEN}${constants.EXPLORER_GIT_CHANGED_MARKER}${GREEN_TAG_CLOSE}`;
            case 'untracked':
                return `${GREEN_TAG_OPEN}${constants.EXPLORER_GIT_UNTRACKED_MARKER}${GREEN_TAG_CLOSE}`;
            default:
                return constants.EXPLORER_GIT_EMPTY_MARKER;
        }
    }
}
