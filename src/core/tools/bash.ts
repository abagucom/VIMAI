export interface BashOperations {
    execute(command: string): Promise<any>;
}
export function createLocalBashOperations(): BashOperations {
    return {
        execute: async (cmd: string) => { return {}; }
    };
}
