import fs from 'fs';
import path from 'path';
import { VimaiApp } from '../src/app/app-entry/app.js';
import { PRIMARY_PANE_ID, SECONDARY_PANE_ID } from '../src/system-panes/pane.js';
import { SplitDirection } from '../src/system-layout/layout.js';

process.on('uncaughtException', (err) => {
    console.error('UNCAUGHT EXCEPTION:', err);
});
process.on('unhandledRejection', (reason: any) => {
    console.error('UNHANDLED REJECTION:', reason?.stack || reason);
});

async function verifyAll() {
    const logs: string[] = [];
    logs.push('======================================================');
    logs.push('--- Starting Comprehensive VIMAI Feature Verification ---');
    logs.push('======================================================');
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

    // Remove any stale state file for a clean verification boot
    const stateFile = path.join(cwd, '.vimai-state.json');
    if (fs.existsSync(stateFile)) {
        try { fs.unlinkSync(stateFile); } catch {}
    }

    logs.push('\n[1] Initializing and Booting VimaiApp...');
    const app = new VimaiApp(cwd);
    await (app as any).run();

    const paneManager = (app as any).paneManager;
    const sidebarHost = (app as any).sidebarHost;
    const sidebarNav = (app as any).sidebarNav;
    const screen = (app as any).screen;

    // Verify 1: Initial layout and panes
    logs.push('\n[2] Verifying Layout & Panes...');
    const panes = paneManager.getAllPanes();
    const paneIds = panes.map((p: any) => p.id);
    logs.push(`  Initial pane IDs: ${JSON.stringify(paneIds)}`);
    assert(paneIds.includes(PRIMARY_PANE_ID), `Contains PRIMARY_PANE_ID (${PRIMARY_PANE_ID})`);
    assert(paneIds.includes(SECONDARY_PANE_ID), `Contains SECONDARY_PANE_ID (${SECONDARY_PANE_ID})`);
    assert(!paneIds.includes(5), 'Does NOT contain legacy OUTPUT_PANE_ID (5)');
    assert(!paneIds.includes(6), 'Does NOT contain legacy BUFFER_LOG_PANE_ID (6)');
    assert(paneIds.length === 2, 'Default layout contains exactly 2 content panes (Editor + Terminal)');

    // Verify editor command is using vim
    const primaryPane = paneManager.getPane(PRIMARY_PANE_ID);
    logs.push(`  Primary pane command: "${primaryPane?.lastCommand}"`);
    const commandParts = primaryPane?.lastCommand?.trim().split(/\s+/) || [];
    const baseExec = commandParts.find(p => p === 'vim' || p === 'nvim' || p.endsWith('/vim') || p.endsWith('/nvim'));
    assert(
        baseExec === 'vim' || (baseExec?.endsWith('/vim') ?? false),
        `Primary editor pane uses vim executable instead of neovim (found: "${baseExec}")`
    );

    // Verify pane labels
    const secondaryPane = paneManager.getPane(SECONDARY_PANE_ID);
    const primaryLabel = (app as any).buildPaneLabel(primaryPane, false);
    const secondaryLabel = (app as any).buildPaneLabel(secondaryPane, false);
    assert(primaryLabel.includes('EDITOR'), `Primary pane is labeled EDITOR (got: "${primaryLabel.trim()}")`);
    assert(secondaryLabel.includes('TERMINAL'), `Pane 4 is labeled TERMINAL (got: "${secondaryLabel.trim()}")`);

    // Verify terminal is below editor pane
    const initialLayout = paneManager.getLayout();
    assert(
        initialLayout.type === 'Split' && initialLayout.direction === SplitDirection.Horizontal,
        'Default layout is split horizontally (Terminal is just below Editor pane)'
    );

    // Verify 2: Sidebar NAV Plugins (no output, no history memory)
    logs.push('\n[3] Verifying Sidebar NAV & Registered Plugins...');
    const allPluginIds = sidebarHost.getAllPluginIds();
    logs.push(`  Active plugin IDs: ${JSON.stringify(allPluginIds)}`);
    assert(!allPluginIds.includes('output'), 'Output plugin is NOT registered');
    assert(!allPluginIds.includes('history_memory'), 'History memory plugin is NOT in NAV');
    assert(allPluginIds.includes('explorer'), 'Explorer plugin is registered');
    assert(allPluginIds.includes('file_search'), 'File Search plugin is registered');
    assert(allPluginIds.includes('search'), 'Search plugin is registered');
    assert(allPluginIds.includes('git'), 'Git plugin is registered');
    assert(allPluginIds.includes('aicoder'), 'Aicoder plugin is registered');
    assert(allPluginIds.includes('command_palette'), 'Command Palette plugin is registered');

    // Verify 3: Tab Button Focus Cycling
    logs.push('\n[4] Verifying Focus Cycling (Tab / Shift+Tab)...');
    const focusTargets = (app as any).buildFocusTargets();
    logs.push(`  Focus ring targets: ${JSON.stringify(focusTargets)}`);
    assert(
        JSON.stringify(focusTargets) === JSON.stringify(['sidebarNav', 'sidebar', PRIMARY_PANE_ID, SECONDARY_PANE_ID]),
        'Focus ring consists of: [sidebarNav, sidebar, Primary Pane (3), Secondary Pane (4)]'
    );

    // Test cycling forward: sidebarNav -> sidebar -> 3 -> 4 -> sidebarNav
    (app as any).focusTarget('sidebarNav');
    (app as any).focusNextPane();
    assert(screen.focused === (app as any).sidebar, 'Tab from sidebarNav focuses sidebar');

    (app as any).focusNextPane();
    const primaryBox = (app as any).paneBoxes.get(PRIMARY_PANE_ID);
    assert(screen.focused === primaryBox, 'Tab from sidebar focuses Primary Pane (3)');

    (app as any).focusNextPane();
    const secondaryBox = (app as any).paneBoxes.get(SECONDARY_PANE_ID);
    assert(screen.focused === secondaryBox, 'Tab from Primary Pane focuses Secondary Pane (4)');

    (app as any).focusNextPane();
    assert(screen.focused === sidebarNav, 'Tab from Secondary Pane wraps back to sidebarNav');

    // Test cycling backward: sidebarNav -> 4 -> 3
    (app as any).focusPreviousPane();
    assert(screen.focused === secondaryBox, 'Shift+Tab moves back to Secondary Pane (4)');

    (app as any).focusPreviousPane();
    assert(screen.focused === primaryBox, 'Shift+Tab moves back to Primary Pane (3)');

    // Verify 4: Mouse Click Navigation on Panes and Sidebar
    logs.push('\n[5] Verifying Mouse Click Handling on Panes & Sidebars...');
    secondaryBox.emit('click');
    assert(paneManager.getActivePaneId() === SECONDARY_PANE_ID, 'Clicking Secondary Pane activates pane 4');

    primaryBox.emit('click');
    assert(paneManager.getActivePaneId() === PRIMARY_PANE_ID, 'Clicking Primary Pane activates pane 3');

    sidebarNav.emit('click');
    assert(screen.focused === sidebarNav, 'Clicking sidebarNav focuses sidebarNav');

    (app as any).sidebar.emit('click');
    assert(screen.focused === (app as any).sidebar, 'Clicking sidebar focuses sidebar');

    // Verify 5: Navigating Each Sidebar Feature (Clicking NAV tabs)
    logs.push('\n[6] Verifying Navigation across All Sidebar Plugins...');
    for (const pluginId of allPluginIds) {
        sidebarHost.activateView(pluginId);
        await sidebarHost.waitForView(pluginId);
        (app as any).refreshSidebar();
        assert(sidebarHost.getActiveViewId() === pluginId, `Navigating to "${pluginId}" activates it`);

        // Verify exactly one item in NAV is selected
        const navItems: string[] = (sidebarNav as any).items?.map((it: any) => it.getContent?.() ?? it.content ?? '') ?? [];
        const navSelected = navItems.filter((line: string) => line.trimStart().startsWith('>'));
        assert(navSelected.length === 1, `Exactly one view is marked with '>' in NAV (found: ${navSelected.length}, active: ${pluginId})`);
        assert(navSelected[0].includes(pluginId), `NAV marker matches active view "${pluginId}" (found: "${navSelected[0]?.trim()}")`);

        // Check active view can render lines
        const lines = sidebarHost.renderActiveLines(40, 20);
        assert(Array.isArray(lines), `Plugin "${pluginId}" renders ${lines.length} lines cleanly`);

        if (pluginId === 'command_palette') {
            assert(lines.some((l: string) => l.includes('Add Folder to Workspace')), 'Command palette contains "Add Folder to Workspace"');
            assert(lines.some((l: string) => l.includes('Remove Folder from Workspace')), 'Command palette contains "Remove Folder from Workspace"');
            assert(!lines.some((l: string) => l.includes('Remove External')), 'Command palette does NOT contain "Remove External"');
            const selectedLines = lines.filter((l: string) => l.startsWith('>'));
            assert(selectedLines.length === 1, `Exactly one option is selected in command palette (found: ${selectedLines.length})`);
        }
    }

    // Switch back to explorer
    sidebarHost.activateView('explorer');
    await sidebarHost.waitForView('explorer');

    // Verify 6: Pane Layout Operations (Split, Resize, Close, Reset)
    logs.push('\n[7] Verifying Dynamic Pane Operations...');
    // Focus primary pane
    (app as any).focusTarget(PRIMARY_PANE_ID);

    // Resizing height on initial horizontal split
    const resizeHeightOk = paneManager.resizeFocusedHeight(0.05);
    assert(resizeHeightOk === true, 'Resize focused height on initial horizontal split succeeds');

    // Split vertical
    const prevCountV = paneManager.getAllPanes().length;
    (app as any).splitFocusedPane(SplitDirection.Vertical);
    assert(paneManager.getAllPanes().length === prevCountV + 1, 'Split vertical increases pane count by 1 (now 3)');

    // Resizing width on vertical split
    const resizeWidthOk = paneManager.resizeFocusedWidth(0.05);
    assert(resizeWidthOk === true, 'Resize focused width on vertical split succeeds');

    // Split horizontal
    const prevCountH = paneManager.getAllPanes().length;
    (app as any).splitFocusedPane(SplitDirection.Horizontal);
    assert(paneManager.getAllPanes().length === prevCountH + 1, 'Split horizontal increases pane count by 1 (now 4)');

    // Add Tab
    const prevCountTab = paneManager.getAllPanes().length;
    (app as any).addTabToFocusedPane();
    assert(paneManager.getAllPanes().length === prevCountTab + 1, 'Adding tab increases pane count by 1 (now 5)');

    // Close focused pane
    const prevCountClose = paneManager.getAllPanes().length;
    (app as any).closeFocusedPane();
    assert(paneManager.getAllPanes().length === prevCountClose - 1, 'Pane count decremented after close (now 4)');

    // Reset layout
    await (app as any).resetPaneRuntime();
    const resetPanes = paneManager.getAllPanes().map((p: any) => p.id);
    logs.push(`  Panes after reset: ${JSON.stringify(resetPanes)}`);
    assert(resetPanes.length === 2, 'Reset layout returns to exactly 2 panes');
    assert(resetPanes.includes(PRIMARY_PANE_ID) && resetPanes.includes(SECONDARY_PANE_ID), 'Reset layout contains primary and secondary panes');
    const resetLayout = paneManager.getLayout();
    assert(
        resetLayout.type === 'Split' && resetLayout.direction === SplitDirection.Horizontal,
        'Reset layout is split horizontally (Terminal is just below Editor pane)'
    );
    const postResetSecondary = paneManager.getPane(SECONDARY_PANE_ID);
    const postResetLabel = (app as any).buildPaneLabel(postResetSecondary, false);
    assert(postResetLabel.includes('TERMINAL'), `Pane 4 is labeled TERMINAL after reset (got: "${postResetLabel.trim()}")`);

    // Verify 7: Help Overlay
    logs.push('\n[8] Verifying Shortcuts Help Overlay...');
    assert((app as any).helpVisible === false, 'Help overlay initially hidden');
    (app as any).toggleHelp(true);
    assert((app as any).helpVisible === true, 'Help overlay toggled visible');
    assert((app as any).helpBox.hidden === false, 'Help box element is visible');
    (app as any).toggleHelp(false);
    assert((app as any).helpVisible === false, 'Help overlay toggled hidden');
    assert((app as any).helpBox.hidden === true, 'Help box element is hidden');

    // Clean shutdown of background sessions without exiting process
    logs.push('\n[9] Cleaning up...');
    try {
        (app as any).stopNavClockTimer();
        (app as any).disposeAllPaneSessions();
        (app as any).pluginManager.stopAll();
        screen.destroy();
    } catch (e) {
        logs.push(`  Cleanup notice: ${e}`);
    }

    logs.push('\n======================================================');
    logs.push(`Verification Summary: ${passCount} Passed, ${failCount} Failed`);
    logs.push('======================================================');

    const resultOutput = logs.join('\n') + '\n';
    try {
        fs.writeFileSync(path.join(cwd, 'scripts', 'verification-results.txt'), resultOutput, 'utf-8');
    } catch (e) {
        console.error('Failed to write results file:', e);
    }

    // Write to stderr so it does not get swallowed by blessed screen escapes
    process.stderr.write(resultOutput);

    if (failCount > 0) {
        process.exit(1);
    } else {
        process.exit(0);
    }
}

verifyAll().catch(err => {
    console.error('Verification encountered an uncaught error:', err);
    process.exit(1);
});
