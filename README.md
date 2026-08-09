# VIMAI

## Start

1. Install `node`, `npm`, `podman`, `neovim`, `git`, `python3`, `build-essential`, `unzip`, and `util-linux`.

2. Optional: place your GGUF model in `~/Desktop/llama/models/`.

3. Install dependencies:

```bash
npm install
```

4. Start development mode:

```bash
npm run dev
```

5. If the Podman dev flow gets stuck or starts with stale state, run a clean retry:

```bash
npm run podman:llama-down
npm run podman:dev-setup
npm run dev
```

6. Start the app normally:

```bash
npm start
```

7. Stop the llama.cpp sidecar when you are done:

```bash
npm run podman:llama-down
```

8. If you want to run without Podman, use:

```bash
npm run dev:local
npm run start:local
```
