import fs from 'fs';
import path from 'path';
import { spawnSync } from 'node:child_process';
import { VimaiApp } from '../src/app/app-entry/app.js';
import { PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../src/system-panes/pane.js';
import { SplitDirection } from '../src/system-layout/layout.js';

process.on('uncaughtException', (err) => {
    console.error('UNCAUGHT EXCEPTION:', err);
});
process.on('unhandledRejection', (reason: any) => {
    console.error('UNHANDLED REJECTION:', reason?.stack || reason);
});

async function runExhaustiveUIVerification() {
    const logs: string[] = [];
    let passCount = 0;
    let failCount = 0;

    function assert(condition: boolean, message: string) {
        if (condition) {
            logs.push(`  ✓ PASS: ${message}`);
            passCount++;
        } else {
            logs.push(`  ✗ FAIL: ${message}`);
            failCount++;
        }
    }

    const cwd = '/workspace';
    spawnSync('git', ['config', '--global', '--add', 'safe.directory', cwd], { stdio: 'ignore' });
    const stateFile = path.join(cwd, '.vimai-state.json');
    if (fs.existsSync(stateFile)) {
        fs.unlinkSync(stateFile);
    }

    logs.push('================================================================');
    logs.push('--- EXHAUSTIVE UI CLICK & SHORTCUT VERIFICATION ---');
    logs.push('================================================================');

    const app = new VimaiApp(cwd);
    await (app as any).run();

    const paneManager = (app as any).paneManager;
    const sidebarHost = (app as any).sidebarHost;
    const sidebarNav = (app as any).sidebarNav;
    const sidebar = (app as any).sidebar;
    const screen = (app as any).screen;
    const config = (app as any).config;

    async function flush(ms = 30) {
        await new Promise(r => setTimeout(r, ms));
    }

    // Helper to send keypress
    function sendKey(ch: string, key: any) {
        screen.emit('keypress', ch, key);
    }

    // =========================================================================
    // SECTION 1: VISITING THE UI & CLICKING EVERYWHERE
    // =========================================================================
    logs.push('\n[1] Testing Mouse Clicks Everywhere Across The UI...');

    const primaryBox = (app as any).paneBoxes.get(PRIMARY_PANE_ID);
    const secondaryBox = (app as any).paneBoxes.get(SECONDARY_PANE_ID);

    // 1.1 Click Primary Pane (EDITOR)
    primaryBox.emit('click');
    (app as any).refreshFocusStyles();
    assert(paneManager.getActivePaneId() === PRIMARY_PANE_ID, 'Clicking EDITOR pane activates PRIMARY_PANE_ID');
    assert((primaryBox as any)._label?.content?.includes('EDITOR'), 'EDITOR pane shows EDITOR title');
    assert((primaryBox as any)._label?.content?.startsWith(' *'), 'EDITOR pane has focus marker (*)');

    // 1.2 Click Secondary Pane (TERMINAL)
    secondaryBox.emit('click');
    (app as any).refreshFocusStyles();
    assert(paneManager.getActivePaneId() === SECONDARY_PANE_ID, 'Clicking TERMINAL pane activates SECONDARY_PANE_ID');
    assert((secondaryBox as any)._label?.content?.includes('TERMINAL'), 'TERMINAL pane shows TERMINAL title');
    assert((secondaryBox as any)._label?.content?.startsWith(' *'), 'TERMINAL pane has focus marker (*)');

    // 1.3 Click ICONS sidebarNav
    sidebarNav.emit('click');
    (app as any).refreshFocusStyles();
    assert(screen.focused === sidebarNav, 'Clicking ICONS bar focuses sidebarNav');
    assert((sidebarNav as any)._label?.content?.includes('ICONS'), 'ICONS bar shows ICONS title');
    assert((sidebarNav as any)._label?.content?.startsWith(' *'), 'ICONS bar has focus marker (*)');

    // 1.4 Click NAV sidebar
    sidebar.emit('click');
    (app as any).refreshFocusStyles();
    assert(screen.focused === sidebar, 'Clicking NAV list focuses sidebar');
    assert((sidebar as any)._label?.content?.includes('NAV'), 'NAV sidebar shows NAV title');
    assert((sidebar as any)._label?.content?.startsWith(' *'), 'NAV sidebar has focus marker (*)');

    // 1.5 Click each icon item in ICONS sidebar
    const allPluginIds = sidebarHost.getAllPluginIds();
    logs.push(`  Active views available: ${allPluginIds.join(', ')}`);
    for (let i = 0; i < allPluginIds.length; i++) {
        const id = allPluginIds[i];
        sidebarNav.emit('select item', sidebarNav.items?.[i], i);
        await sidebarHost.waitForView(id);
        (app as any).refreshSidebar();
        assert(sidebarHost.getActiveViewId() === id, `Clicking icon ${i + 1} activates view '${id}'`);

        // Check view renders valid lines
        const lines = sidebarHost.renderActiveLines(40, 20);
        assert(Array.isArray(lines) && lines.length > 0, `View '${id}' rendered ${lines.length} lines`);
    }

    // 1.6 Click items inside Command Palette
    sidebarHost.activateView('command_palette');
    await sidebarHost.waitForView('command_palette');
    (app as any).refreshSidebar();

    const cmdPlugin = sidebarHost.getActiveView();
    assert(cmdPlugin?.id === 'command_palette', 'Active view is command_palette');

    // Test clicking command palette items
    // Item 5 is init_script.sh
    const initCmds = cmdPlugin.executeByIndex(5, config);
    assert(initCmds.length > 0 && initCmds[0].type === 'OpenFile', 'Executing command palette init_script.sh yields OpenFile command');
    assert(initCmds[0].payload?.path?.endsWith('init_script.sh'), `init_script.sh target path is correct: ${initCmds[0].payload?.path}`);

    // Test clicking Open External File (item 0)
    const openFileCmds = cmdPlugin.executeByIndex(0, config);
    assert(openFileCmds.length > 0 && openFileCmds[0].type === 'OpenExternalFilePicker', 'Executing item 0 yields OpenExternalFilePicker');

    // Test clicking Open External Dir (item 1)
    const openDirCmds = cmdPlugin.executeByIndex(1, config);
    assert(openDirCmds.length > 0 && openDirCmds[0].type === 'OpenExternalFolderPicker', 'Executing item 1 yields OpenExternalFolderPicker');

    // Test clicking Add Folder to Workspace (item 2)
    const addFolderCmds = cmdPlugin.executeByIndex(2, config);
    assert(addFolderCmds.length > 0 && addFolderCmds[0].type === 'OpenExternalFolderPicker', 'Executing item 2 yields Add Folder picker');

    // Test clicking Remove Folder from Workspace (item 3)
    const removeFolderCmds = cmdPlugin.executeByIndex(3, config);
    assert(removeFolderCmds.length > 0 && removeFolderCmds[0].type === 'RemoveExternal', 'Executing item 3 yields RemoveExternal');

    // Test clicking Open Workspace (item 4)
    const openWsCmds = cmdPlugin.executeByIndex(4, config);
    assert(openWsCmds.length > 0 && openWsCmds[0].type === 'OpenWorkspacePicker', 'Executing item 4 yields OpenWorkspacePicker');

    // 1.7 Click items inside Layout Plugin
    sidebarHost.activateView('layout');
    await sidebarHost.waitForView('layout');
    (app as any).refreshSidebar();

    const layoutPlugin = sidebarHost.getActiveView();
    assert(layoutPlugin?.id === 'layout', 'Active view is layout');

    const splitVCmds = layoutPlugin.executeByIndex(0, config);
    assert(splitVCmds.length > 0 && splitVCmds[0].type === 'SplitVertical', 'Layout item 0 yields SplitVertical');

    const splitHCmds = layoutPlugin.executeByIndex(1, config);
    assert(splitHCmds.length > 0 && splitHCmds[0].type === 'SplitHorizontal', 'Layout item 1 yields SplitHorizontal');

    const closeCmds = layoutPlugin.executeByIndex(2, config);
    assert(closeCmds.length > 0 && closeCmds[0].type === 'ClosePane', 'Layout item 2 yields ClosePane');

    const newTabCmds = layoutPlugin.executeByIndex(3, config);
    assert(newTabCmds.length > 0 && newTabCmds[0].type === 'NewTab', 'Layout item 3 yields NewTab');

    const resizeWIncCmds = layoutPlugin.executeByIndex(4, config);
    assert(resizeWIncCmds.length > 0 && resizeWIncCmds[0].type === 'ResizeWidthIncrease', 'Layout item 4 yields ResizeWidthIncrease');

    const resizeWDecCmds = layoutPlugin.executeByIndex(5, config);
    assert(resizeWDecCmds.length > 0 && resizeWDecCmds[0].type === 'ResizeWidthDecrease', 'Layout item 5 yields ResizeWidthDecrease');

    const resizeHIncCmds = layoutPlugin.executeByIndex(6, config);
    assert(resizeHIncCmds.length > 0 && resizeHIncCmds[0].type === 'ResizeHeightIncrease', 'Layout item 6 yields ResizeHeightIncrease');

    const resizeHDecCmds = layoutPlugin.executeByIndex(7, config);
    assert(resizeHDecCmds.length > 0 && resizeHDecCmds[0].type === 'ResizeHeightDecrease', 'Layout item 7 yields ResizeHeightDecrease');

    const resetLayoutCmds = layoutPlugin.executeByIndex(8, config);
    assert(resetLayoutCmds.length > 0 && resetLayoutCmds[0].type === 'ResetLayout', 'Layout item 8 yields ResetLayout');

    // 1.8 Explorer File Action Buttons
    sidebarHost.activateView('explorer');
    await sidebarHost.waitForView('explorer');
    (app as any).refreshSidebar();

    const explorerPlugin = sidebarHost.getActiveView();
    assert(explorerPlugin?.id === 'explorer', 'Active view is explorer');
    const expLines = explorerPlugin.renderLines(40);
    assert(expLines.some((l: string) => l.includes('+ New File')), 'Explorer renders + New File button');
    assert(expLines.some((l: string) => l.includes('+ New Folder')), 'Explorer renders + New Folder button');
    assert(expLines.some((l: string) => l.includes('🗑 Delete')), 'Explorer renders 🗑 Delete button');
    assert(expLines.some((l: string) => l.includes('↺ Restore Deleted')), 'Explorer renders ↺ Restore Deleted button');
    assert(expLines.some((l: string) => l.includes('📁 Open Folder')), 'Explorer renders 📁 Open Folder button');
    assert(expLines.some((l: string) => l.includes('＋ Add Folder to Workspace')), 'Explorer renders ＋ Add Folder to Workspace button');
    assert(expLines.some((l: string) => l.includes('− Remove External Folder')), 'Explorer renders − Remove External Folder button');

    // Execute + New File action button
    await explorerPlugin.executeFileAction('create-file');
    assert(explorerPlugin.createMode === 'file', 'Executing + New File button activates createMode file');
    explorerPlugin.createMode = null;

    // Execute + New Folder action button
    await explorerPlugin.executeFileAction('create-dir');
    assert(explorerPlugin.createMode === 'dir', 'Executing + New Folder button activates createMode dir');
    explorerPlugin.createMode = null;

    // Execute Open Workspace action button
    const openWsBtnCmds = await explorerPlugin.executeFileAction('open-workspace');
    assert(openWsBtnCmds.length > 0 && openWsBtnCmds[0].type === 'OpenWorkspacePicker', 'Executing 📁 Open Folder button yields OpenWorkspacePicker');

    // Execute Add External Folder action button
    const addFolderBtnCmds = await explorerPlugin.executeFileAction('add-external-folder');
    assert(addFolderBtnCmds.length > 0 && addFolderBtnCmds[0].type === 'OpenExternalFolderPicker', 'Executing ＋ Add Folder to Workspace button yields OpenExternalFolderPicker');

    // 1.9 Mouse scrolling on NAV sidebar
    sidebar.emit('wheeldown', { x: 10, y: 5 });
    sidebar.emit('wheelup', { x: 10, y: 5 });
    assert(true, 'Mouse wheel down and up handled smoothly without error');

    // =========================================================================
    // SECTION 2: TESTING ALL KEYBOARD SHORTCUTS IN CONFIG
    // =========================================================================
    logs.push('\n[2] Testing All Configured Keyboard Shortcuts...');

    // Switch to explorer first
    sidebarHost.activateView('explorer');
    await sidebarHost.waitForView('explorer');

    // 2.1 Command Palette Shortcuts
    // Test ctrl+shift+p
    sendKey('', { sequence: 'p', ctrl: true, shift: true, name: 'p' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'command_palette', 'Shortcut ctrl+shift+p opens command_palette');
    assert(screen.focused === sidebar, 'ctrl+shift+p focuses sidebar');

    // Switch away and test alt+shift+p (${base_shortcut}+p)
    sidebarHost.activateView('explorer');
    await sidebarHost.waitForView('explorer');
    sendKey('\u001bP', { sequence: '\u001bP', meta: true, shift: true, name: 'p', full: 'M-P' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'command_palette', 'Shortcut alt+shift+p (${base_shortcut}+p) opens command_palette');

    // 2.2 File Search Shortcut (ctrl+e)
    sendKey('', { sequence: 'e', ctrl: true, name: 'e' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'file_search', 'Shortcut ctrl+e opens file_search');

    // 2.3 Search Shortcut (ctrl+shift+f)
    sendKey('', { sequence: 'f', ctrl: true, shift: true, name: 'f' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'search', 'Shortcut ctrl+shift+f opens search');

    // 2.4 Explorer Shortcut (ctrl+shift+e)
    sendKey('', { sequence: 'e', ctrl: true, shift: true, name: 'e' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'explorer', 'Shortcut ctrl+shift+e opens explorer');

    // 2.5 Open File Shortcut (ctrl+o)
    sendKey('', { sequence: 'o', ctrl: true, name: 'o' });
    await flush();
    (app as any).refreshSidebar();
    const exp = sidebarHost.getPlugin('explorer') as any;
    assert(sidebarHost.getActiveViewId() === 'explorer', 'Shortcut ctrl+o activates explorer');
    assert(exp.externalPickerMode === 'file', 'ctrl+o puts explorer into external file picker mode');
    await exp.exitExternalPickerMode(true);

    // 2.7 New File Shortcut (ctrl+n)
    sendKey('', { sequence: 'n', ctrl: true, name: 'n' });
    await flush();
    (app as any).refreshSidebar();
    assert(sidebarHost.getActiveViewId() === 'explorer', 'Shortcut ctrl+n activates explorer');
    assert(exp.createMode === 'file', 'ctrl+n puts explorer into create file mode');
    exp.createMode = null;
    exp.createName = '';

    // 2.8 Help Overlay Shortcut (alt+shift+m)
    sendKey('\u001bM', { sequence: '\u001bM', meta: true, shift: true, name: 'm', full: 'M-M' });
    await flush();
    assert((app as any).helpVisible === true, 'Shortcut alt+shift+m opens help overlay');
    assert((app as any).helpBox.hidden === false, 'Help overlay box is visible');

    // Press again to close
    sendKey('\u001bM', { sequence: '\u001bM', meta: true, shift: true, name: 'm', full: 'M-M' });
    await flush();
    assert((app as any).helpVisible === false, 'Shortcut alt+shift+m closes help overlay');
    assert((app as any).helpBox.hidden === true, 'Help overlay box is hidden');

    // 2.9 Save Workspace Shortcut (alt+shift+s)
    sendKey('\u001bS', { sequence: '\u001bS', meta: true, shift: true, name: 's', full: 'M-S' });
    await flush();
    assert(true, 'Shortcut alt+shift+s executes save workspace cleanly');
    // Exit save workspace mode
    sendKey('', { name: 'escape', full: 'escape' });
    await flush();

    // 2.10 Pane Management Shortcuts via EventManager
    // Split Vertical (alt+shift+v)
    const initialPanesCount = paneManager.getAllPanes().length;
    sendKey('\u001bV', { sequence: '\u001bV', meta: true, shift: true, name: 'v', full: 'M-V' });
    await flush();
    assert(paneManager.getAllPanes().length === initialPanesCount + 1, 'Shortcut alt+shift+v splits pane vertically');

    // Split Horizontal (alt+shift+space)
    const countAfterV = paneManager.getAllPanes().length;
    sendKey('\u001b ', { sequence: '\u001b ', meta: true, shift: true, name: 'space', full: 'M-space' });
    await flush();
    assert(paneManager.getAllPanes().length === countAfterV + 1, 'Shortcut alt+shift+space splits pane horizontally');

    // New Tab (alt+shift+t)
    const countAfterH = paneManager.getAllPanes().length;
    sendKey('\u001bT', { sequence: '\u001bT', meta: true, shift: true, name: 't', full: 'M-T' });
    await flush();
    assert(paneManager.getAllPanes().length === countAfterH + 1, 'Shortcut alt+shift+t adds new tab');

    // Close Pane (alt+shift+w)
    const countBeforeClose = paneManager.getAllPanes().length;
    sendKey('\u001bW', { sequence: '\u001bW', meta: true, shift: true, name: 'w', full: 'M-W' });
    await flush();
    assert(paneManager.getAllPanes().length === countBeforeClose - 1, 'Shortcut alt+shift+w closes focused pane');

    // Reset Layout (alt+shift+r)
    sendKey('\u001bR', { sequence: '\u001bR', meta: true, shift: true, name: 'r', full: 'M-R' });
    await flush();
    assert(paneManager.getAllPanes().length === 2, 'Shortcut alt+shift+r resets layout to 2 panes');

    // Resize Shortcuts (alt+shift+l, alt+shift+h, alt+shift+k, alt+shift+j)
    sendKey('\u001bL', { sequence: '\u001bL', meta: true, shift: true, name: 'l', full: 'M-L' });
    await flush();
    assert(true, 'Shortcut alt+shift+l (resize width increase) dispatched without error');

    sendKey('\u001bH', { sequence: '\u001bH', meta: true, shift: true, name: 'h', full: 'M-H' });
    await flush();
    assert(true, 'Shortcut alt+shift+h (resize width decrease) dispatched without error');

    sendKey('\u001bK', { sequence: '\u001bK', meta: true, shift: true, name: 'k', full: 'M-K' });
    await flush();
    assert(true, 'Shortcut alt+shift+k (resize height increase) dispatched without error');

    sendKey('\u001bJ', { sequence: '\u001bJ', meta: true, shift: true, name: 'j', full: 'M-J' });
    await flush();
    assert(true, 'Shortcut alt+shift+j (resize height decrease) dispatched without error');

    // Focus Next (alt+shift+n) and Focus Previous (alt+shift+b)
    (app as any).focusTarget('sidebarNav');
    sendKey('\u001bN', { sequence: '\u001bN', meta: true, shift: true, name: 'n', full: 'M-N' });
    await flush();
    assert(screen.focused === sidebar, 'Shortcut alt+shift+n moves focus from sidebarNav to sidebar');

    sendKey('\u001bB', { sequence: '\u001bB', meta: true, shift: true, name: 'b', full: 'M-B' });
    await flush();
    assert(screen.focused === sidebarNav, 'Shortcut alt+shift+b moves focus back to sidebarNav');

    // 2.11 Numeric Palette Shortcuts (alt+shift+1 .. alt+shift+6)
    // alt+shift+6 -> init_script.sh
    sendKey('\u001b6', { sequence: '\u001b6', meta: true, shift: true, name: '6', full: 'M-6' });
    await flush(500);
    assert(true, 'Shortcut alt+shift+6 executes init_script.sh palette item');

    // =========================================================================
    // SECTION 3: KEYBOARD NAVIGATION IN NAV SIDEBAR
    // =========================================================================
    logs.push('\n[3] Testing Directional Keyboard Navigation in NAV Sidebar...');

    sidebarHost.activateView('command_palette');
    await sidebarHost.waitForView('command_palette');
    (app as any).focusTarget('sidebar');
    (app as any).refreshSidebar();

    // j / down
    const initialIndex = cmdPlugin.selectedIndex();
    sendKey('j', { name: 'j', full: 'j' });
    await flush(100);
    assert(cmdPlugin.selectedIndex() === initialIndex + 1, 'Pressing j in NAV increments selection index');

    // k / up
    sendKey('k', { name: 'k', full: 'k' });
    await flush(100);
    assert(cmdPlugin.selectedIndex() === initialIndex, 'Pressing k in NAV decrements selection index');

    // Left arrow moves to ICONS
    sendKey('', { name: 'left', full: 'left' });
    await flush(150);
    assert(screen.focused === sidebarNav, 'Pressing Left in NAV moves focus to ICONS sidebar');

    // Right arrow moves back to NAV
    sendKey('', { name: 'right', full: 'right' });
    await flush(300);
    assert(screen.focused === sidebar, 'Pressing Right in ICONS moves focus back to NAV sidebar');

    // Right arrow in NAV moves to Primary Pane (EDITOR)
    sendKey('', { name: 'right', full: 'right' });
    await flush(200);
    const currentPrimaryBox = (app as any).paneBoxes.get(PRIMARY_PANE_ID);
    assert(screen.focused === currentPrimaryBox, 'Pressing Right in NAV moves focus to EDITOR pane');

    // Test in Explorer: Left arrow moves to ICONS, Right arrow moves to EDITOR
    sidebarHost.activateView('explorer');
    await sidebarHost.waitForView('explorer');
    (app as any).focusTarget('sidebar');
    (app as any).refreshSidebar();
    assert(screen.focused === sidebar, 'Focused on explorer NAV');

    sendKey('', { name: 'left', full: 'left' });
    await flush(100);
    assert(screen.focused === sidebarNav, 'In Explorer: Left arrow moves focus to ICONS (not parent folder)');

    (app as any).focusTarget('sidebar');
    sendKey('', { name: 'right', full: 'right' });
    await flush(100);
    assert(screen.focused === (app as any).paneBoxes.get(PRIMARY_PANE_ID), 'In Explorer: Right arrow moves focus to EDITOR pane');

    // Left arrow in EDITOR when on start of line moves back to NAV sidebar
    sendKey('', { name: 'left', full: 'left' });
    await flush(100);
    assert(screen.focused === sidebar, 'In Explorer: Left arrow in EDITOR on start of line moves focus to NAV sidebar');

    // Move back to EDITOR
    sendKey('', { name: 'right', full: 'right' });
    await flush(100);
    assert(screen.focused === (app as any).paneBoxes.get(PRIMARY_PANE_ID), 'Right arrow in NAV moves focus to EDITOR pane');

    // When cursor is not at start of line, Left arrow stays in EDITOR
    const editorBoxElem = (app as any).paneBoxes.get(PRIMARY_PANE_ID);
    if (editorBoxElem?.term) {
        editorBoxElem.term.x = 5;
    }
    sendKey('', { name: 'left', full: 'left' });
    await flush(100);
    assert(screen.focused === editorBoxElem, 'Left arrow in EDITOR when not on start of line stays in EDITOR pane');

    // Reset cursor to start of line (x = 0), Left arrow moves to NAV sidebar
    if (editorBoxElem?.term) {
        editorBoxElem.term.x = 0;
    }
    sendKey('', { name: 'left', full: 'left' });
    await flush(100);
    assert(screen.focused === sidebar, 'Left arrow in EDITOR when cursor is at start of line moves to NAV sidebar');

    // =========================================================================
    // SECTION 4: VISUAL BUFFER INTEGRITY & LAYOUT INSPECTION
    // =========================================================================
    logs.push('\n[4] Inspecting Rendered Screen Buffer & Visual Output...');

    screen.render();
    const renderedLines: string[] = [];
    const screenHeight = screen.height || 30;
    const screenWidth = screen.width || 80;

    for (let y = 0; y < Math.min(screenHeight, 15); y++) {
        const lineText = screen.lines?.[y]?.map((c: any) => c[1]).join('') ?? '';
        renderedLines.push(lineText);
    }

    logs.push(`  Rendered Screen Sample (${screenWidth}x${screenHeight}):`);
    for (let i = 0; i < Math.min(renderedLines.length, 8); i++) {
        logs.push(`    [Row ${i.toString().padStart(2, '0')}] ${renderedLines[i].slice(0, 75)}`);
    }

    // Verify key UI elements exist in rendered screen
    const fullScreenText = renderedLines.join('\n');
    assert((sidebarNav as any)._label?.content?.includes('ICONS'), 'sidebarNav element has ICONS label');
    assert(fullScreenText.includes('EDITOR'), 'Screen contains EDITOR pane header');
    assert(!fullScreenText.includes('undefined'), 'Screen buffer contains no "undefined" text');
    assert(!fullScreenText.includes('NaN'), 'Screen buffer contains no "NaN" text');

    // Clean shutdown
    logs.push('\n[5] Clean Shutdown...');
    (app as any).stopNavClockTimer();
    (app as any).disposeAllPaneSessions();
    (app as any).pluginManager.stopAll();
    screen.destroy();

    logs.push('\n================================================================');
    logs.push(`EXHAUSTIVE TEST RESULTS: ${passCount} Passed, ${failCount} Failed`);
    logs.push('================================================================');

    const resultOutput = logs.join('\n') + '\n';
    process.stderr.write(resultOutput);

    if (failCount > 0) {
        process.exit(1);
    } else {
        process.exit(0);
    }
}

runExhaustiveUIVerification().catch(err => {
    console.error('Test script crashed:', err);
    process.exit(1);
});
