import { SidebarCommand, SidebarCommandType } from '../../core/plugins.js';
import { GitService } from './git.service.js';
import { GitItem, GitItemType } from './git.types.js';

export class GitActions {
    static async handleItemSelect(
        item: GitItem, 
        service: GitService,
        refresh: () => Promise<void>,
        executeAction: (action: string) => Promise<SidebarCommand[]>
    ): Promise<SidebarCommand[]> {
        if (!item) return [];

        switch (item.type) {
            case GitItemType.Action:
                return await executeAction(item.payload);
            case GitItemType.File:
                if (item.staged) {
                    await service.unstageFile(item.label);
                } else {
                    await service.stageFile(item.label);
                }
                await refresh();
                break;
            case GitItemType.Branch:
                await service.checkout(item.label);
                await refresh();
                break;
        }
        return [];
    }

    static async execute(
        action: string, 
        service: GitService, 
        refresh: () => Promise<void>
    ): Promise<SidebarCommand[]> {
        switch (action) {
            case 'refresh':
                await refresh();
                break;
            case 'stage_all':
                await service.stageAll();
                await refresh();
                break;
            case 'commit':
                return [{ type: SidebarCommandType.SetStatus, payload: 'Commit logic not yet granularly ported' }];
            case 'push':
                await service.push();
                return [{ type: SidebarCommandType.SetStatus, payload: 'Pushed changes' }];
            case 'pull':
                await service.pull();
                return [{ type: SidebarCommandType.SetStatus, payload: 'Pulled changes' }];
        }
        return [];
    }
}
