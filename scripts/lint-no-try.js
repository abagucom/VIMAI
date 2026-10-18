import fs from 'fs';
import path from 'path';

const WORKSPACE_ROOT = process.cwd();
const TARGET_DIRS = ['src', 'plugins'];

function stripCommentsAndStrings(code) {
  return code.replace(
    /(\/\*[\s\S]*?\*\/)|(\/\/[^\n]*)|("(?:\\.|[^"\\])*")|('(?:\\.|[^'\\])*')|(`(?:\\.|[^`\\])*`)/g,
    (match, m1, m2) => {
      const newlines = match.split('\n').length - 1;
      return '\n'.repeat(newlines);
    }
  );
}

function getFiles(dir) {
  const absDir = path.join(WORKSPACE_ROOT, dir);
  if (!fs.existsSync(absDir)) return [];
  let results = [];
  const entries = fs.readdirSync(absDir, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.name === 'node_modules' || entry.name === 'dist') continue;
    const full = path.join(absDir, entry.name);
    const rel = path.relative(WORKSPACE_ROOT, full);
    if (entry.isDirectory()) {
      results = results.concat(getFiles(rel));
    } else if (/\.(ts|js|tsx|jsx)$/.test(entry.name)) {
      results.push(rel);
    }
  }
  return results;
}

let totalViolations = 0;
const violations = [];

for (const dir of TARGET_DIRS) {
  const files = getFiles(dir);
  for (const file of files) {
    const raw = fs.readFileSync(path.join(WORKSPACE_ROOT, file), 'utf8');
    const stripped = stripCommentsAndStrings(raw);
    const rawLines = raw.split('\n');
    const strippedLines = stripped.split('\n');

    for (let i = 0; i < strippedLines.length; i++) {
      if (/\btry\s*\{/.test(strippedLines[i])) {
        totalViolations++;
        violations.push({
          file,
          line: i + 1,
          code: rawLines[i].trim(),
        });
      }
    }
  }
}

if (totalViolations > 0) {
  console.error('\n❌ LINT ERROR: Forbidden "try" statements detected:');
  console.error(`Found ${totalViolations} instance(s) of "try" in codebase:\n`);
  for (const v of violations) {
    console.error(`  ${v.file}:${v.line} -> ${v.code}`);
  }
  console.error('\nError suppression and fallbacks using "try-catch" are strictly forbidden.');
  process.exit(1);
} else {
  console.log('✅ LINT CHECK PASSED: 0 "try" statements found in src/ and plugins/.');
  process.exit(0);
}

