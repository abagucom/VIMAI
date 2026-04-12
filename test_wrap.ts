import { TextUtils } from './src/plugins/aicoder/text_utils.js';

const text = `Top line

Middle line 1
Middle line 2

Bottom line`;

console.log(TextUtils.wrapText(text, 50));
