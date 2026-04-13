import * as path from 'path';
import { ExplorerEntry } from './explorer.types.js';
import * as constants from './explorer.constants.js';

export class ExplorerViewBuilder {
    static renderLines(items: ExplorerEntry[], selectedIndex: number, expanded: Set<string>): string[] {
        return items.map((item, i) => {
            const indent = '  '.repeat(item.depth);
            const marker = i === selectedIndex ? constants.EXPLORER_SELECTED_MARKER : constants.EXPLORER_UNSELECTED_MARKER;
            const prefix = item.isDir ? (expanded.has(item.path) ? '▼ ' : '▶ ') : '  ';
            const name = path.basename(item.path);
            return `${marker} ${indent}${prefix}${name}`;
        });
    }
}
