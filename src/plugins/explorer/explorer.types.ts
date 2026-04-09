export interface ExplorerEntry {
    path: string;
    isDir: boolean;
    depth: number;
    rootIndex: number;
}

export interface ExplorerState {
    expanded: string[];
    roots: string[];
    selected: number;
}
