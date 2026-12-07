const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const { sendRequest } = require('../src/route-tester');

test('route tester sends headers and a body, formats JSON, and confines the request to its server', async t => {
  const server = http.createServer(async (req, res) => {
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    res.writeHead(201, { 'X-Test': 'received' });
    res.end(JSON.stringify({ method: req.method, path: req.url, header: req.headers['x-input'], body: Buffer.concat(chunks).toString() }));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const origin = 'http://127.0.0.1:' + server.address().port;
  const input = { path: '/tasks?preview=1', headers: 'X-Input: hello', body: '{"id":42}' };
  const result = await sendRequest(origin, 'POST', input);
  assert.match(result.headers, /x-test: received/);
  assert.match(result.status, /^201/);
  assert.equal(result.body, JSON.stringify({ method: 'POST', path: input.path, header: 'hello', body: input.body }, null, 2));
  await assert.rejects(sendRequest(origin, 'GET', { ...input, path: '//elsewhere.test/' }), /project server/);
});
