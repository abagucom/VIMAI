import fs from 'fs';
import path from 'path';

const WORKSPACE_ROOT = process.cwd();

const TARGET_ROOTS = [
  'src',
  'tests',
  'plugins',
  'packages/ai/src',
  'packages/ai/test',
  'packages/tui/src',
  'packages/tui/test',
  'packages/agent/src',
  'packages/agent/test',
];

let totalViolations = 0;

function checkDirectory(relPath) {
  const absPath = path.join(WORKSPACE_ROOT, relPath);
  if (!fs.existsSync(absPath)) return;

  const entries = fs.readdirSync(absPath, { withFileTypes: true });
  const subDirs = entries.filter(e => e.isDirectory() && e.name !== 'node_modules' && e.name !== 'dist');
  const files = entries.filter(e => e.isFile());

  const depth = relPath.split('/').length;
  const isRoot = TARGET_ROOTS.includes(relPath);
  const isLeaf = subDirs.length === 0;

  const violations = [];

  // Check for numbered/synthetic directory names (e.g., core1, misc2, output1, etc.)
  const folderBasename = path.basename(relPath);
  if (/[a-zA-Z]+[0-9]+$/.test(folderBasename)) {
    violations.push(`[NUMBERED FOLDER NAME] '${folderBasename}' must be meaningfully named without numbered suffixes`);
  }

  // Depth check (max 4 folders from workspace root)
  if (depth > 4) {
    violations.push(`[DEPTH > 4] depth=${depth} (files: ${files.length}, subdirs: ${subDirs.length})`);
  }

  if (isRoot) {
    // Root exception: unlimited sub-folders, max 1 file (index.ts)
    if (files.length > 1) {
      violations.push(`[ROOT > 1 FILE] ${files.length} files: ${files.map(f => f.name).join(', ')}`);
    } else if (files.length === 1 && files[0].name !== 'index.ts') {
      violations.push(`[ROOT FILE NOT index.ts] file: ${files[0].name}`);
    }
  } else if (!isLeaf) {
    // Non-leaf folder: max 4 subdirs, max 1 file (index.ts)
    if (subDirs.length > 4) {
      violations.push(`[NON-LEAF > 4 SUBDIRS] ${subDirs.length} subdirs: ${subDirs.map(d => d.name).join(', ')}`);
    }
    if (files.length > 1) {
      violations.push(`[NON-LEAF > 1 FILE] ${files.length} files: ${files.map(f => f.name).join(', ')}`);
    } else if (files.length === 1 && files[0].name !== 'index.ts') {
      violations.push(`[NON-LEAF FILE NOT index.ts] file: ${files[0].name}`);
    }
  } else {
    // Leaf folder: max 4 files, 0 subdirs
    if (files.length > 4) {
      violations.push(`[LEAF > 4 FILES] ${files.length} files: ${files.map(f => f.name).join(', ')}`);
    }
  }

  if (violations.length > 0) {
    totalViolations += violations.length;
    console.error(`${relPath}`);
    violations.forEach(v => console.error('  ' + v));
  }

  for (const subDir of subDirs) {
    checkDirectory(path.join(relPath, subDir.name));
  }
}

console.log('=== CHECKING FOLDER STRUCTURE ===');
for (const root of TARGET_ROOTS) {
  checkDirectory(root);
}

if (totalViolations > 0) {
  console.error(`\n❌ FOLDER STRUCTURE AUDIT FAILED: ${totalViolations} violations found.`);
  process.exit(1);
} else {
  console.log('✅ FOLDER STRUCTURE AUDIT PASSED: 0 violations found.');
}
