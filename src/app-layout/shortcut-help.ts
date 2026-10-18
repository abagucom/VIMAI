import { Config } from '../app/app-entry/config.js';
import {
    HELP_FOOTER,
    EXPLORER_SHORTCUTS_HEADER,
    EXPLORER_OPEN_PROMPT_HELP,
    EXPLORER_OPEN_FILE_HELP,
    EXPLORER_OPEN_DIR_HELP,
    EXPLORER_OPEN_WORKSPACE_HELP,
    EXPLORER_CREATE_FILE_HELP,
    EXPLORER_CREATE_DIR_HELP,
    EXPLORER_REMOVE_EXTERNAL_HELP,
    STATUS_BAR_BASE_LABEL,
    STATUS_BAR_BASE_ALIAS,
    STATUS_BAR_SEGMENT_SEPARATOR,
    STATUS_BAR_BINDING_SEPARATOR,
    STATUS_BAR_COMPACT_BINDING_SEPARATOR,
} from './navigation-utils.js';

export function buildShortcutHelpLines(config: Config): string[] {
    return [
        'Focus cue: the active panel label starts with *.',
        'Selection cue: the active row uses > plus a high-contrast highlight.',
        `${config.shortcuts.command_palette.join(' | ')} : open command palette`,
        `${config.shortcuts.search.join(' | ')} : open search`,
        `${config.shortcuts.file_search_popup.join(' | ')} : open file search`,
        `${config.shortcuts.explorer.join(' | ')} : open explorer`,
        `${config.shortcuts.aicoder.join(' | ')} : open aicoder`,
        `${config.shortcuts.open_file.join(' | ')} : open any file on disk`,
        `${config.shortcuts.new_file.join(' | ')} : create new file`,
        `${config.shortcuts.split_vertical.join(' | ')} : split vertically`,
        `${config.shortcuts.split_horizontal.join(' | ')} : split horizontally`,
        `${config.shortcuts.new_tab.join(' | ')} : open new tab in focused pane`,
        `${config.shortcuts.focus_next.join(' | ')} : focus next panel`,
        `${config.shortcuts.focus_previous.join(' | ')} : focus previous panel`,
        `${config.shortcuts.close_pane.join(' | ')} : close focused pane`,
        `${config.shortcuts.reset_layout.join(' | ')} : reset pane layout`,
        `${config.shortcuts.resize_width_increase.join(' | ')} : increase pane width`,
        `${config.shortcuts.resize_width_decrease.join(' | ')} : decrease pane width`,
        `${config.shortcuts.resize_height_increase.join(' | ')} : increase pane height`,
        `${config.shortcuts.resize_height_decrease.join(' | ')} : decrease pane height`,
        `${config.shortcuts.save_workspace.join(' | ')} : save workspace`,
        `${config.shortcuts.help.join(' | ')} : toggle shortcuts help`,
        `${config.shortcuts.quit.join(' | ')} : quit app`,
        EXPLORER_SHORTCUTS_HEADER,
        `${formatHelpChord(config.explorer.shortcuts.tree_open_prefix)} : ${EXPLORER_OPEN_PROMPT_HELP}`,
        `${formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_file)} : ${EXPLORER_OPEN_FILE_HELP}`,
        `${formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_dir)} : ${EXPLORER_OPEN_DIR_HELP}`,
        `${formatHelpChord(config.explorer.shortcuts.tree_open_prefix, config.explorer.shortcuts.tree_open_workspace)} : ${EXPLORER_OPEN_WORKSPACE_HELP}`,
        `${formatHelpChord(config.explorer.shortcuts.tree_create_dir_prefix, config.explorer.shortcuts.tree_create_file)} : ${EXPLORER_CREATE_FILE_HELP}`,
        `${formatHelpChord(config.explorer.shortcuts.tree_create_dir_prefix, config.explorer.shortcuts.tree_create_dir)} : ${EXPLORER_CREATE_DIR_HELP}`,
        `${config.explorer.shortcuts.tree_remove_external.join(' | ')} : ${EXPLORER_REMOVE_EXTERNAL_HELP}`,
        HELP_FOOTER,
    ];
}

export function formatHelpChord(prefixBindings: string[], actionBindings: string[] = []): string {
    if (actionBindings.length === 0) {
        return prefixBindings.join(' | ');
    }

    return prefixBindings.flatMap(prefixBinding => actionBindings.map(actionBinding => `${prefixBinding} then ${actionBinding}`)).join(' | ');
}

export function buildStatusBarContent(config: Config): string {
    const baseShortcut = config.shortcuts.base_shortcut || '';
    const formatBindings = (bindings: string[]) => formatStatusBarBindings(bindings, baseShortcut);
    const split = formatBindings([...config.shortcuts.split_vertical, ...config.shortcuts.split_horizontal]);
    const resize = formatBindings([
        ...config.shortcuts.resize_width_decrease,
        ...config.shortcuts.resize_height_decrease,
        ...config.shortcuts.resize_height_increase,
        ...config.shortcuts.resize_width_increase,
    ]);
    const focus = formatBindings([...config.shortcuts.focus_next, ...config.shortcuts.focus_previous]);
    const search = formatBindings(config.shortcuts.search);
    const fileSearch = formatBindings(config.shortcuts.file_search_popup);
    const palette = formatBindings(config.shortcuts.command_palette);
    const help = formatBindings(config.shortcuts.help);
    const quit = formatBindings(config.shortcuts.quit);
    const reset = formatBindings(config.shortcuts.reset_layout);
    const saveWS = formatBindings(config.shortcuts.save_workspace);

    return [
        `${STATUS_BAR_BASE_LABEL} ${baseShortcut}`,
        `Search ${search}`,
        `File Search ${fileSearch}`,
        `Palette ${palette}`,
        `Split ${split}`,
        `Resize ${resize}`,
        `Focus ${focus}`,
        `Reset ${reset}`,
        `Save WS ${saveWS}`,
        `Help ${help}`,
        `Quit ${quit}`,
    ].join(STATUS_BAR_SEGMENT_SEPARATOR);
}

export function formatStatusBarBindings(bindings: string[], baseShortcut: string): string {
    const baseAliasPrefix = `${STATUS_BAR_BASE_ALIAS}+`;
    const compactedBindings: string[] = [];

    for (const binding of bindings.map(item => formatStatusBarBinding(item, baseShortcut))) {
        const lastBinding = compactedBindings.at(-1);
        if (binding.startsWith(baseAliasPrefix) && lastBinding?.startsWith(baseAliasPrefix)) {
            compactedBindings[compactedBindings.length - 1] = `${lastBinding}${STATUS_BAR_COMPACT_BINDING_SEPARATOR}${binding.slice(baseAliasPrefix.length)}`;
            continue;
        }
        compactedBindings.push(binding);
    }

    return compactedBindings.join(STATUS_BAR_BINDING_SEPARATOR);
}

export function formatStatusBarBinding(binding: string, baseShortcut: string): string {
    const basePrefix = baseShortcut ? `${baseShortcut}+` : '';
    if (basePrefix && binding.startsWith(basePrefix)) {
        return `${STATUS_BAR_BASE_ALIAS}+${binding.slice(basePrefix.length)}`;
    }
    return binding === baseShortcut ? STATUS_BAR_BASE_ALIAS : binding;
}
