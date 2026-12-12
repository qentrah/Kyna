// Each entry supplies the signature, behavior and example used by editor help.
const functions = {
  print: ['(...values: any): void', 'Writes the values to the terminal.', 'print("Ready", 3100);'],
  log: ['(...values: any): void', 'Writes the values to the terminal in argument order.', 'log("GET", "/health");'],
  logColor: ['(color: str, message: str): void', 'Writes a colored terminal message.', 'logColor("green", "Ready");'],
  intDiv: ['(a: int, b: int): int', 'Returns the signed integer quotient truncated toward zero.', 'intDiv(-7, 2)'],
  typeOf: ['(value: any): str', 'Returns the runtime type name.', 'typeOf(42)'],
  len: ['(value: any): int', 'Counts elements or text characters.', 'len("hello")'],
  push: ['(values: array, value: any): void', 'Appends one element to the array.', 'push(items, "new");'],
  pop: ['(values: array): any', 'Removes and returns the final element.', 'pop(items)'],
  keys: ['(value: object): array', 'Returns the field names.', 'keys({ port: 3100 })'],
  readFile: ['(path: str): str', 'Reads the contents of a text file.', 'readFile("frontend/bucket/index.html")'],
  writeFile: ['(path: str, content: str): bool', 'Writes text to the file at path.', 'writeFile("note.txt", "Hello")'],
  readJsonFile: ['(path: str): any', 'Reads a file and parses its JSON.', 'readJsonFile("settings.json")'],
  writeJsonFile: ['(path: str, value: any): bool', 'Serializes a value to a JSON file.', 'writeJsonFile("settings.json", { port: 3100 })'],
  createDirectory: ['(path: str): bool', 'Creates a directory.', 'createDirectory("uploads")'],
  fileExists: ['(path: str): bool', 'Checks whether the path exists.', 'fileExists("kyna.toml")'],
  removePath: ['(path: str): bool', 'Removes the specified path.', 'removePath("draft.txt")'],
  listDirectory: ['(path: str): array', 'Lists directory entries.', 'listDirectory("src")'],
  processEnv: ['(name: str): any', 'Reads an environment variable.', 'processEnv("PORT")'],
  processRun: ['(command: str): int', 'Runs a command and returns its exit status.', 'processRun("ky check")'],
  sleep: ['(milliseconds: int): void', 'Waits for the given duration.', 'sleep(250);'],
  httpGet: ['(url: str): str', 'Requests a URL and returns the response text.', 'httpGet("http://localhost:3100/health")'],
  fetch: ['(url: str, options?: object): object', 'Sends an HTTP request and returns its response.', 'fetch("http://localhost:3100/health")'],
  fetchResult: ['(url: str, options?: object): object', 'Returns a response or a transport error.', 'fetchResult("http://localhost:3100/health")'],
  collectGarbage: ['(): void', 'Runs a garbage collection pass.', 'collectGarbage();'],
  gcStats: ['(): str', 'Returns runtime heap statistics.', 'print(gcStats());'],
  error: ['(message: any): void', 'Raises a language error that catch can handle.', 'error("Missing title");'],
  filter: ['(values: array, keep: fn): array', 'Returns elements for which the predicate is true.', 'filter(users, isActive)'],
  sort: ['(values: array, compare?: fn): array', 'Returns the elements in sorted order.', 'sort([3, 1, 2])'],
  map: ['(values: array, transform: fn): array', 'Transforms each element and returns the results.', 'map(users, displayName)'],
  reduce: ['(values: array, combine: fn, initial: any): any', 'Combines the elements into one result.', 'reduce(numbers, add, 0)'],
  find: ['(values: array, predicate: fn): any', 'Returns the first matching element.', 'find(users, isActive)'],
  any: ['(values: array, predicate: fn): bool', 'Checks whether at least one element matches.', 'any(users, isActive)'],
  all: ['(values: array, predicate: fn): bool', 'Checks whether every element matches.', 'all(users, isActive)'],
  unique: ['(values: array): array', 'Returns the distinct elements.', 'unique([1, 1, 2])'],
  call: ['(functionValue: fn, arguments: array): any', 'Invokes the function with the supplied arguments.', 'call(add, [1, 2])'],
  createApiStore: ['(records: array): object', 'Creates an in-memory store with CRUD methods.', 'createApiStore([])'],
  osName: ['(): str', 'Returns the operating system name.', 'print(osName());'],
  osArchitecture: ['(): str', 'Returns the host architecture.', 'print(osArchitecture());'],
  osWorkingDirectory: ['(): str', 'Returns the working directory.', 'print(osWorkingDirectory());'],
  terminalIsInteractive: ['(): bool', 'Checks whether the terminal is interactive.', 'terminalIsInteractive()'],
  terminalSupportsColor: ['(): bool', 'Checks whether the terminal supports color.', 'terminalSupportsColor()'],
  textContains: ['(text: str, part: str): bool', 'Checks whether text contains the substring.', 'textContains("hello", "ell")'],
  textFind: ['(text: str, part: str): int?', 'Returns the first Unicode scalar index of a substring or null if absent.', 'textFind("hello", "ell")'],
  textSlice: ['(text: str, start: int, end?: int): str', 'Extracts a range of characters.', 'textSlice("hello", 1)'],
  textReplace: ['(text: str, old: str, replacement: str): str', 'Replaces matching text.', 'textReplace("hello", "h", "H")'],
  textSplit: ['(text: str, separator: str): array', 'Splits text at the separator.', 'textSplit("a,b", ",")'],
  textTrim: ['(text: str): str', 'Removes surrounding whitespace.', 'textTrim(" hello ")'],
  textLower: ['(text: str): str', 'Converts text to lowercase.', 'textLower("GET")'],
  textUpper: ['(text: str): str', 'Converts text to uppercase.', 'textUpper("get")']
};
for (const format of ['json', 'toml', 'xml']) {
  const dataType = format === 'json' ? 'any' : 'object';
  functions[format + 'Parse'] = ['(text: str): ' + dataType, 'Parses ' + format.toUpperCase() + ' text.', format + 'Parse(source)'];
  functions[format + 'Stringify'] = ['(value: ' + dataType + '): str', 'Serializes a value as ' + format.toUpperCase() + ' text.', format + 'Stringify(record)'];
}
for (const [alias, original] of Object.entries({wait:'sleep', build:'processRun', bubbleSort:'sort'})) {
  const [signature, description, example] = functions[original];
  functions[alias] = [signature, description, example.replace(original, alias)];
}
const methods = {
  console: {log:'log'}, process: {env:'processEnv', run:'processRun', json:'jsonParse', stringify:'jsonStringify'},
  fs: {read:'readFile', write:'writeFile', readJson:'readJsonFile', writeJson:'writeJsonFile', createDirectory:'createDirectory', exists:'fileExists', remove:'removePath', list:'listDirectory'},
  os: {name:'osName', architecture:'osArchitecture', cwd:'osWorkingDirectory'},
  terminal: {interactive:'terminalIsInteractive', supportsColor:'terminalSupportsColor'},
  collections: Object.fromEntries(['map','reduce','find','any','all','unique','sort'].map(name => [name,name])),
  toml: {parse:'tomlParse', stringify:'tomlStringify'}, xml: {parse:'xmlParse', stringify:'xmlStringify'}
};
function describeBuiltin(name) {
  const [space, member] = name.split('.');
  const canonical = member ? methods[space]?.[member] : name;
  if (!Object.hasOwn(functions, canonical)) return;
  const [signature, description, example] = functions[canonical];
  const sample = name === 'console.log' ? 'console.log(request.method, request.path);' : example.replace(canonical, name);
  return '*Built-in function*\n\n```kyna\n' + name + signature + '\n```\n\n' + description + '\n\n**Example**\n\n```kyna\n' + sample + '\n```';
}
module.exports = {functions, describeBuiltin};
