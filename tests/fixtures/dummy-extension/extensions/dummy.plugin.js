exports.pluginId = 'dummy-extension';
exports.pluginOrder = 999;
exports.createBuiltinPlugin = function createBuiltinPlugin() {
    return {
        id: 'dummy-extension',
        label: 'dummy',
        commandLabel() { return 'dummy'; },
        renderLines() { return ['Dummy Extension Line 1']; },
        handleKey() { return []; },
        handleClick() { return []; },
        restoreState() {},
        persistState() { return {}; },
    };
};
