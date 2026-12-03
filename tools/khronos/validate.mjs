// Run the official Khronos glTF-Validator on one or more .glb/.gltf files.
// usage: node tools/khronos/validate.mjs out/x.glb [more.glb ...] [--json]
// Prints errors/warnings/infos/hints per file; exit code 1 if any file has errors.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
const require = createRequire(import.meta.url);
const validator = require('gltf-validator');

const args = process.argv.slice(2);
const json = args.includes('--json');
const files = args.filter((a) => a !== '--json');
if (files.length === 0) {
  console.error('usage: node tools/khronos/validate.mjs file.glb [...] [--json]');
  process.exit(2);
}
let failed = false;
for (const f of files) {
  const bytes = new Uint8Array(readFileSync(f));
  const report = await validator.validateBytes(bytes, {
    uri: path.basename(f),
    maxIssues: 200,
    externalResourceFunction: (uri) =>
      Promise.resolve(new Uint8Array(readFileSync(path.join(path.dirname(f), decodeURIComponent(uri))))),
  });
  const i = report.issues;
  if (i.numErrors > 0) failed = true;
  if (json) {
    console.log(JSON.stringify(report, null, 2));
    continue;
  }
  const info = report.info || {};
  console.log(`${f}: ${i.numErrors} errors, ${i.numWarnings} warnings, ${i.numInfos} infos, ${i.numHints} hints` +
    ` | ${info.animationCount ?? 0} anims, ${info.materialCount ?? 0} mats, ${info.drawCallCount ?? '?'} draws,` +
    ` ${info.totalVertexCount ?? '?'} verts, ${info.totalTriangleCount ?? '?'} tris, ${info.maxInfluences ?? 0} max influences`);
  for (const m of i.messages) {
    const sev = ['ERROR', 'WARN', 'INFO', 'HINT'][m.severity] ?? m.severity;
    console.log(`  ${sev} ${m.code} ${m.pointer ?? ''}: ${m.message}`);
  }
}
process.exit(failed ? 1 : 0);
