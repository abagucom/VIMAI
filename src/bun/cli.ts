#!/usr/bin/env node
import { restoreSandboxEnv } from "./restore-sandbox-env.js";

restoreSandboxEnv();

await import("../index.js");
