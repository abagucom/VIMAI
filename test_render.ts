import { AICoderViewBuilder } from './src/plugins/aicoder/view-builder.js';

const MOCK_STATE = {
    provider: 'Ollama',
    availableProviders: ['Ollama'],
    model: 'qwen3.5:9b',
    options: { temperature: 0 },
    modelOpen: false,
    optionsOpen: false,
    selectedOptionIdx: 0,
    providerOpen: false,
    availableModels: ['qwen3.5:9b'],
    metadataParsed: false,
    selectedHeaderSection: 'provider' as const,
    selectedRow: 0,
    sendEnabled: true,
    editingEnabled: true,
};

const messages = [
    { role: 'user', content: 'what is my name', requestId: 'req1' },
];

const rows = AICoderViewBuilder.renderLines(
    messages as any, [], '', '', '', 100, 0, 0, MOCK_STATE as any, 40
);

for (const row of rows) {
    if (row.trim().length > 0) {
        console.log(`line: [${row}]`);
    }
}
