#!/usr/bin/env node
import { APP_NAME } from "../app/app-entry/config.js";
import { runCli } from "../../packages/agent/src/index.js";
import { restoreSandboxEnv } from "./restore-sandbox-env.js";

process.title = APP_NAME;
process.emitWarning = (() => {}) as typeof process.emitWarning;

restoreSandboxEnv();

await runCli();
