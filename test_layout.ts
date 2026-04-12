import { AICoderPlugin } from './src/plugins/aicoder/aicoder.plugin.js';
import { ConfigManager } from './src/core/config.js';

async function run() {
    const config = await ConfigManager.load('vimai.toml');
    const plugin = new AICoderPlugin(() => {}, config);
    // Add messages to simulate streaming
    plugin.messages.push({ role: 'user', content: 'hello' });
    let content = '';
    for (let i = 0; i < 50; i++) {
        content += 'Line ' + i + '\n';
        plugin['messages'][1] = { role: 'assistant', content, pending: true };
        plugin['syncTranscriptAfterContentChange']();
        console.log('transcriptScroll:', plugin['transcriptScroll']);
    }
}
run();
