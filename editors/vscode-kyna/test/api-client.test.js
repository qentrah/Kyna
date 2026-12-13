const test = require('node:test');
const assert = require('node:assert/strict');
const Module = require('node:module');
const load = Module._load;
Module._load = function(name, ...args) { return name === 'vscode' ? {} : load.call(this, name, ...args); };
const { prepareRequest } = require('../src/api-client');
Module._load = load;
const { memberIndex } = require('../src/member-index');
const base = 'http://localhost:3000';
const draft = { method: 'POST', path: '/tickets/:id', params: {id:'a/b'}, query: 'tag=a&tag=b',
  headers: 'X-Ticket: 12', body: '{"title":"Example"}' };

test('ticket request preserves repeated query keys, JSON and encoded path values', () => {
  const { endpoint, options } = prepareRequest(base, draft);
  assert.equal(endpoint.href, base + '/tickets/a%2Fb?tag=a&tag=b');
  assert.equal(options.headers.get('content-type'), 'application/json');
  assert.equal(options.headers.get('x-ticket'), '12');
  assert.equal(options.body, draft.body);
  for (const overrides of [{body:'{'}, {params:{}}, {headers:'bad'}, {path:'//example.org/'}])
    assert.throws(() => prepareRequest(base, {...draft, ...overrides}));
  assert.equal(prepareRequest(base, {...draft, method:'GET'}).options.body, undefined);
});

test('inherited fields resolve to source and overrides win', () => {
  const source = 'class Ticket { title: str; fn close(): bool { return true; } }\n' +
    'class Issue extends Ticket { override fn close(): bool { return super.close(); } }\n' +
    'var issue = new Issue(); # class Fake {\nissue.title;';
  const members = memberIndex(source, 'issue', source.length);
  assert.equal(members.get('title').offset, source.indexOf('title'));
  assert.equal(members.get('close').owner, 'Issue');
  assert.equal(memberIndex(source, 'super', source.indexOf('super.close')).get('close').owner, 'Ticket');
});
