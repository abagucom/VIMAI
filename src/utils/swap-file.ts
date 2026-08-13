import * as path from 'path';
import * as os from 'os';
import fs from 'fs-extra';

export type SwapFileAction = 'delete' | 'edit_anyway' | 'recover' | 'read_only';

export interface ProcessSwapFileResult {
    swapFilesFound: string[];
    deletedSwapFiles: string[];
    actionTaken: SwapFileAction;
}

/**
 * Finds potential Vim/Neovim swap file paths for target files and all swap files in Neovim swap directories.
 */
export function findSwapFiles(filePath: string, cwd: string = process.cwd()): string[] {
    const resolvedFilePath = filePath ? path.resolve(cwd, filePath) : '';
    const dir = resolvedFilePath ? path.dirname(resolvedFilePath) : cwd;
    const basename = resolvedFilePath ? path.basename(resolvedFilePath) : '';

    const found = new Set<string>();

    const isAnySwapFile = (fileName: string): boolean => {
        return /\.sw[a-z0-9]?$/i.test(fileName) || fileName.includes('.sw');
    };

    const isSwapFileForTarget = (fileName: string): boolean => {
        if (!isAnySwapFile(fileName)) {
            return false;
        }

        if (!basename) {
            return true;
        }

        const encodedPath = resolvedFilePath.replace(/\//g, '%');
        const encodedRelative = filePath.replace(/\//g, '%');
        const stem = basename.includes('.') ? basename.split('.')[0] : basename;

        return (
            fileName.includes(basename) ||
            fileName.includes(stem) ||
            fileName.includes(encodedPath) ||
            fileName.includes(encodedRelative) ||
            fileName.startsWith(`.${basename}.sw`)
        );
    };

    // 1. Check target file local directory
    if (fs.existsSync(dir)) {
        try {
            const files = fs.readdirSync(dir);
            for (const file of files) {
                if (isSwapFileForTarget(file)) {
                    const fullPath = path.join(dir, file);
                    if (fs.existsSync(fullPath) && fs.statSync(fullPath).isFile()) {
                        found.add(fullPath);
                    }
                }
            }
        } catch {
            // Ignore read errors
        }
    }

    // 2. Directories to scan for Neovim swap storage:
    const candidateDirs = new Set<string>([
        cwd,
        path.resolve(cwd, '.vimai'),
    ]);

    let curr = dir;
    while (curr && curr !== path.parse(curr).root) {
        candidateDirs.add(curr);
        candidateDirs.add(path.join(curr, '.vimai'));
        curr = path.dirname(curr);
    }

    const swapSubDirs = [
        'nvim/data/nvim/swap',
        'nvim/state/nvim/swap',
        'nvim/cache/nvim/swap',
        'data/nvim/swap',
        'state/nvim/swap',
        'cache/nvim/swap',
        'swap',
    ];

    const swapRootDirs = new Set<string>();
    for (const base of candidateDirs) {
        for (const sub of swapSubDirs) {
            swapRootDirs.add(path.join(base, sub));
        }
    }

    const home = os.homedir();
    swapRootDirs.add(path.join(home, '.local', 'share', 'nvim', 'swap'));
    swapRootDirs.add(path.join(home, '.local', 'state', 'nvim', 'swap'));
    swapRootDirs.add(path.join(home, '.cache', 'nvim', 'swap'));

    const scanDirectory = (targetDir: string, depth = 0) => {
        if (depth > 5 || !fs.existsSync(targetDir)) {
            return;
        }
        try {
            const entries = fs.readdirSync(targetDir, { withFileTypes: true });
            for (const entry of entries) {
                const fullPath = path.join(targetDir, entry.name);
                if (entry.isDirectory()) {
                    scanDirectory(fullPath, depth + 1);
                } else if (entry.isFile() && isAnySwapFile(entry.name)) {
                    found.add(fullPath);
                }
            }
        } catch {
            // Ignore read errors
        }
    };

    for (const swapRoot of swapRootDirs) {
        if (fs.existsSync(swapRoot)) {
            scanDirectory(swapRoot);
        }
    }

    return Array.from(found);
}

/**
 * Processes swap files for a given target file based on the configured action.
 */
export function processSwapFiles(filePath: string, action: SwapFileAction = 'delete', cwd: string = process.cwd()): ProcessSwapFileResult {
    const swapFilesFound = findSwapFiles(filePath, cwd);
    const deletedSwapFiles: string[] = [];

    if (swapFilesFound.length > 0 && action === 'delete') {
        for (const swapPath of swapFilesFound) {
            try {
                fs.removeSync(swapPath);
                deletedSwapFiles.push(swapPath);
            } catch {
                // Ignore removal errors
            }
        }
    }

    return {
        swapFilesFound,
        deletedSwapFiles,
        actionTaken: action,
    };
}
