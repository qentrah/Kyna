// Shared by the suggestion list, hover cards and signature help.
const http = {
  fetch: ['http.fetch(url: str, options?: object): object',
    'Send an HTTP or HTTPS request. The default method is GET. Set method, headers, a string body, or a positive timeout in milliseconds in options. Inspect status or ok before reading text() or json(). Transport failures throw. HTTP error statuses still return a response.',
    'const reply = http.fetch("https://example.com/tickets", { timeout: 5000 });'],
  tryFetch: ['http.tryFetch(url: str, options?: object): object',
    'Send the same request as fetch and inspect the result without catching an exception. A completed request supplies response, even for a 404. A transport or validation failure supplies error. ok means the status was 200–299.',
    'const result = http.tryFetch("https://example.com/tickets");\nif (result.ok) { print(result.response.status); }'],
  server: ['http.server(options?: object): object',
    'Create an HTTP application. Register routes with get, post, put, patch or delete, attach middleware with use, then start serving with listen. Optional host and port configure the listener. Project server settings take precedence when running a project.',
    'const app = http.server({ host: "127.0.0.1", port: 3000 });'],
  response: ['http.response(body: any, options?: object): object',
    'Build a reply to return from a route handler. Set status and headers in options. The status defaults to 200.',
    'return http.response("Created", { status: 201, headers: { "X-Ticket": "42" } });'],
  json: ['http.json(value: any, status?: int): object',
    'Serialize a Kyna value as a JSON response and set Content-Type to application/json; charset=utf-8. The default status is 200. Pass 201 when a handler creates a resource.',
    'return http.json({ id: 42, title: "New ticket" }, 201);'],
  redirect: ['http.redirect(url: str, status?: int): object',
    'Return an empty response with a Location header pointing to the supplied URL. The default status is 302. Pass a different redirect status when the client should follow different redirect semantics.',
    'return http.redirect("/tickets/42", 303);']
};

const application = {
  use: ['app.use(handler)', 'Register middleware on the application before starting the server.', 'app.use(requestLogger.handle);'],
  listen: ['app.listen()', 'Start serving the registered routes on the configured host and port.', 'app.listen();']
};
for (const [name, action] of Object.entries({get:'read', post:'create', put:'replace', patch:'update', delete:'remove'})) {
  application[name] = ['app.' + name + '(path: str, handler)',
    'Register a handler for ' + name.toUpperCase() + ' requests. Use :name segments for values available on request.params. Query-string values are available on request.query.',
    'app.' + name + '("/tickets' + (name === 'post' ? '' : '/:id') + '", tickets.' + action + ');'];
}

const response = {
  ok: ['ok: bool', 'True for status codes from 200 through 299.'],
  status: ['status: int', 'HTTP status code returned by the server, such as 201 or 404.'],
  method: ['method: str', 'HTTP method used for this request.'],
  url: ['url: str', 'URL associated with the request.'],
  headers: ['headers: object', 'Response headers returned by the server.'],
  text: ['text(): str', 'Read the response body as text.'],
  json: ['json(): any', 'Decode the response body as a Kyna value. Malformed JSON raises K5100.']
};
const result = {
  ok: response.ok,
  response: ['response: object | null', 'The HTTP response when transport completed, including non-2xx statuses. Null when the request failed before receiving a response.'],
  error: ['error: Error | null', 'A validation or transport error with code and message. Null when transport completed.']
};

function httpMembers(receiver, source) {
  if (receiver === 'http') return http;
  const binding = new RegExp('\\b(?:const|var|let|set)\\s+' + receiver +
    '\\b(?:\\s*:[^=;]+)?\\s*=\\s*(?:await\\s+)?([\\w.]+)\\s*\\(', 'g');
  const call = Array.from(source.matchAll(binding)).pop()?.[1];
  const responseBinding = call === 'fetch' || call === 'http.fetch';
  const resultBinding = call === 'fetchResult' || call === 'http.tryFetch';
  if (responseBinding) return response;
  if (resultBinding) return result;
  if (call === 'http.server' || call?.endsWith('.createApp')) return application;
}

module.exports = { httpMembers, http };
