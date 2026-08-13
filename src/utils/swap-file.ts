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
    if (!filePath) {
        return [];
    }

    const resolvedFilePath = path.resolve(cwd, filePath);
    const dir = path.dirname(resolvedFilePath);
    const basename = path.basename(resolvedFilePath);

    const found = new Set<string>();

    const isAnySwapFile = (fileName: string): boolean => {
        return /\.sw[a-z0-9]?$/i.test(fileName) || fileName.includes('.sw');
    };

    // 1. Local file directory check for target file
    if (fs.existsSync(dir)) {
        try {
            const files = fs.readdirSync(dir);
            for (const file of files) {
                if (file.startsWith(`.${basename}.sw`) || (file.includes(basename) && isAnySwapFile(file))) {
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

    // 2. Direct read of all known Neovim swap directories
    const swapDirs = [
        path.join(cwd, '.vimai', 'nvim', 'data', 'nvim', 'swap'),
        path.join(cwd, '.vimai', 'nvim', 'state', 'nvim', 'swap'),
        path.join(cwd, '.vimai', 'nvim', 'cache', 'nvim', 'swap'),
        path.join(cwd, '.vimai'),
        path.join(os.homedir(), '.local', 'share', 'nvim', 'swap'),
        path.join(os.homedir(), '.local', 'state', 'nvim', 'swap'),
        path.join(os.homedir(), '.cache', 'nvim', 'swap'),
    ];

    const scanDirectory = (targetDir: string, depth = 0) => {
        if (depth > 20 || !fs.existsSync(targetDir)) {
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

    for (const swapDir of swapDirs) {
        scanDirectory(swapDir);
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
