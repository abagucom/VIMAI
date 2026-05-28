# VIMAI

VIMAI is a TypeScript terminal-first IDE prototype.

## Prerequisites & Installation

To run and develop VIMAI, you will need the following tools installed on your system:

1. **Node.js & npm**
   - Required for running the IDE and managing dependencies.
   - Install from: [Node.js Downloads](https://nodejs.org/en/download/)

2. **Neovim**
   - The core editor engine behind the IDE.
   - Install instructions: [Neovim Installation Guide](https://neovim.io/doc/install/)

3. **Tree-sitter CLI**
   - Required by `nvim-treesitter` to compile language parsers.
   - Install globally via npm:
     ```bash
     npm install -g tree-sitter-cli
     ```
   - More info: [Tree-sitter Setup](https://tree-sitter.github.io/tree-sitter/creating-parsers#installation)

4. **Git**
   - Required for version control features and cloning Neovim plugins.
   - Install from: [Git Downloads](https://git-scm.com/downloads)

5. **Python 3**
   - Required for building some native node modules and out-of-process plugins.
   - Install from: [Python Downloads](https://www.python.org/downloads/)

6. **C/C++ Compiler (`gcc-c++` or `build-essential`) & `make`**
   - Required for compiling native dependencies and Tree-sitter parsers.
   - Install via your system's package manager (e.g., `sudo apt install build-essential` or `sudo dnf install gcc-c++ make`).

7. **util-linux & unzip** (Linux only)
   - Required by the setup scripts and Neovim package managers.
   - Install via your system's package manager.

## Getting Started

Once you have installed the prerequisites, install the workspace dependencies:

```bash
npm install
```

Then, you can start the development server:

```bash
npm run dev
```

For a comprehensive guide on features, configuration, and testing, please refer to [Features.md](./Features.md).
