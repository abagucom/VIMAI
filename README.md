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

5. Start the app normally:

```bash
npm start
```

6. Stop the llama.cpp sidecar when you are done:

```bash
npm run podman:llama-down
```

7. If you want to run without Podman, use:

```bash
npm run dev:local
npm run start:local
```
