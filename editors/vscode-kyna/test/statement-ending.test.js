const test = require('node:test');
const assert = require('node:assert/strict');
const { needsSemicolon } = require('../src/statement-ending');

test('Enter terminates complete statements and leaves nested expressions open', () => {
  for (const code of ['app.get("/todos", todos.list)', 'const x = [{a: call()}]', 'const x = {\n a: f()\n}', 'fn show() {\n  send(")")'])
    assert.equal(needsSemicolon(code, ''), true, code);
  for (const code of ['app.get(\n f()', 'const x = {\n a: f()', 'fn list(a: any)', 'if (ready)', 'fn f() {\n}', 'call();', '# call()'])
    assert.equal(needsSemicolon(code, ''), false, code);
  assert.equal(needsSemicolon('call()', '.then()'), false);
});
