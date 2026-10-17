#!/usr/bin/env bash
set -e

export PATH="./node_modules/.bin:$PATH"

# Terminate any existing orphaned VIMAI instances
node -e '
const fs = require("fs");
if (fs.existsSync("/proc")) {
  fs.readdirSync("/proc").filter(f => /^\d+$/.test(f)).forEach(pid => {
    try {
      const cmd = fs.readFileSync(`/proc/${pid}/cmdline`, "utf8");
      if (Number(pid) !== process.pid && Number(pid) !== process.ppid && cmd.includes("src/index.ts") && !cmd.includes("dev-run")) {
        process.kill(Number(pid), "SIGKILL");
      }
    } catch {}
  });
}
' 2>/dev/null || true

npm run build:linked-packages:dev
exec tsx --tsconfig tsconfig.dev.json src/index.ts

