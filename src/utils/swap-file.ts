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

    // 2. Build comprehensive list of directories to scan for Neovim swap files:
    //    a) cwd and cwd/.vimai
    //    b) filePath's directory and all parent directories up to root (and their .vimai folders)
    //    c) Standard Neovim user swap directories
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
        '',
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
        if (depth > 10 || !fs.existsSync(targetDir)) {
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
