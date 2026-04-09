import { simpleGit, SimpleGit, StatusResult } from 'simple-git';
import { GitUndoMode } from './git.types.js';

export class GitService {
    private git: SimpleGit;

    constructor(cwd: string) {
        this.git = simpleGit(cwd);
    }

    async getStatus(): Promise<StatusResult> {
        return await this.git.status();
    }

    async getBranches() {
        return await this.git.branch();
    }

    async stageFile(filepath: string) {
        await this.git.add(filepath);
    }

    async unstageFile(filepath: string) {
        await this.git.reset(['HEAD', filepath]);
    }

    async stageAll() {
        await this.git.add('.');
    }

    async unstageAll() {
        await this.git.reset(['HEAD']);
    }

    async commit(message: string) {
        await this.git.commit(message);
    }

    async push() {
        await this.git.push();
    }

    async pull() {
        await this.git.pull();
    }

    async fetch() {
        await this.git.fetch();
    }

    async checkout(branch: string) {
        await this.git.checkout(branch);
    }

    async undoLastCommit(mode: GitUndoMode) {
        const flag = `--${mode}`;
        await this.git.reset([flag, 'HEAD~1']);
    }

    async getDiff(filepath?: string): Promise<string> {
        if (filepath) {
            return await this.git.diff([filepath]);
        }
        return await this.git.diff();
    }

    static formatRemoteSummary(ahead: number, behind: number): string {
        if (ahead === 0 && behind === 0) return '';
        if (ahead > 0 && behind === 0) return ` | ahead ${ahead}`;
        if (ahead === 0 && behind > 0) return ` | behind ${behind}`;
        return ` | ahead ${ahead} behind ${behind}`;
    }
}
