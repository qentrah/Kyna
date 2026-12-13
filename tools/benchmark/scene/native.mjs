import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';

const run = file => spawnSync(process.argv[2],
    ['run', fileURLToPath(new URL(file, import.meta.url)), '--json'], {encoding: 'utf8'});
const valid = run('validate.ky');
assert.equal(valid.status, 0, valid.stderr);
const invalid = run('invalid.ky');
assert.equal(invalid.status, 1, invalid.stderr);
const [error] = JSON.parse(invalid.stderr).diagnostics;
assert.equal(error.code, 'KVM2301');
assert.match(error.message, /width must be positive/);
assert.deepEqual(error.callFrames.map(f => [f.function, f.line]), [['checkedFrame', 6], ['<module>', 11]]);
