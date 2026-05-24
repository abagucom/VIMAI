---
description: "Instructions for scaffolding VIMAI plugins"
---

# VIMAI Plugin Generation Rules

When asked to create a new feature or plugin, always adhere to the VIMAI out-of-process RPC plugin system or Builtin Plugin structure.

## Built-in Plugin Structure
If creating a built-in plugin (living entirely inside the VIMAI Node.js environment):
1. **Directory**: Create a new directory under `plugins/` (e.g., `plugins/my_feature`).
2. **File Name**: The entry file must end with `.plugin.ts` (e.g., `plugins/my_feature/my_feature.plugin.ts`).
3. **Exports**: The file must export a `BuiltinPluginModule`:
   ```typescript
   import { BuiltinPluginContext, SidebarPlugin, Rect, SidebarCommand } from '../../src/core/plugins.js';
   import { Config } from '../../src/core/config.js';

   export const pluginId = 'my_feature';
   export const pluginOrder = 500;

   export function createBuiltinPlugin(context: BuiltinPluginContext): SidebarPlugin {
       return {
           id: pluginId,
           label: 'My Feature',
           commandLabel() { return 'My Feature'; },
           renderLines(innerWidth: number, viewportHeight?: number): string[] {
               return ['My Feature Content'];
           },
           handleKey(ch: string, key: any, config: Config): SidebarCommand[] | Promise<SidebarCommand[]> {
               return [];
           },
           handleClick(area: Rect, col: number, row: number): SidebarCommand[] {
               return [];
           },
           restoreState(cwd: string, state: any): void {},
           persistState(): any { return {}; }
       };
   }
   ```

## Out-of-process RPC Plugin Structure
If creating an external out-of-process plugin (e.g., Python, Rust):
1. Create the plugin logic inside the `plugins/` directory (e.g., `plugins/python_tool/tool.py`).
2. Instruct the user to register the plugin in their `vimai.toml` under the `[plugins]` table:
   ```toml
   [plugins]
   python_tool = "python3 plugins/python_tool/tool.py"
   ```
3. Use JSON-RPC 2.0 over stdin/stdout for communication.

Always default to a **Built-in Plugin** unless the requested feature requires heavy dependencies, complex compilation (like C++ or Rust), or a distinct language environment (like Python scripts).
