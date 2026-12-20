"""Verify language behavior recorded from revision fc361b3, or compare an external reference tree."""
import argparse
import ast
import json
import re
import subprocess
import tempfile
from pathlib import Path

STRING = r'"(?:\\.|[^"\\])*"'
STRINGS = rf'(?:{STRING}\s*)+'
SOURCE = re.compile(rf'\b(?:runSource|checkSource)\(\s*({STRING}),\s*({STRINGS})(?=\)|,)')
LEX = re.compile(rf'\b(?:kyna::)?lex\(\s*({STRINGS})\)')
NUMERIC = re.compile(rf'\bparity\(\s*({STRINGS}),\s*kyna::Value\(')
# These snippets assert observable behavior without the test-only injected hosts.
RUN_NAMES = {
    "bytecode-json.kyna", "bytecode-json-failure.kyna", "bytecode-collections.kyna",
    "bytecode-text.kyna", "collections.kyna", "vm-callback-failure.kyna",
    "nested-callbacks.kyna", "bytecode-text-failure.kyna", "sort-callback.kyna", "empty-callbacks.kyna",
    "invalid-index.kyna", "zero-remainder.kyna",
}


def concat(strings):
    return ''.join(ast.literal_eval(item) for item in re.findall(STRING, strings))


BYTECODE = re.compile(rf'\bsources\.add\(\s*({STRING}),\s*({STRINGS})\)')
DECLARATION = re.compile(r'\s*(?:class|fn)\s+')
BRACES = re.compile(STRING + r"|[{}]")


def cli_entry_point(text):
    # The VM test API accepts a top-level return. Keep named types/functions
    # at module scope, then execute the remaining statements inside a function.
    index = 0
    while DECLARATION.match(text, index):
        depth = 0
        for token in BRACES.finditer(text, index):
            if token[0] == '{':
                depth += 1
            elif token[0] == '}':
                depth -= 1
                if depth == 0:
                    index = token.end()
                    break
        else:
            raise ValueError('unterminated test declaration')
    return text[:index] + ' fn fixtureResult():any {' + text[index:] + ' return null;} print(fixtureResult());'


def cases(root):
    for path in sorted((root / 'tests').rglob('*.cpp')):
        # Embedding tests register functions and providers that do not exist
        # in the standalone reference CLI.
        if path.parent.name == "native":
            continue
        source = path.read_text(encoding='utf-8')
        patterns = [SOURCE, LEX, NUMERIC, BYTECODE]
        direct = re.compile(rf'\brun\(\s*({STRINGS})\)')
        if path.name == 'test_kyna.cpp':
            patterns.append(direct)
        for pattern in patterns:
            for match in pattern.finditer(source):
                text = concat(match.group(match.lastindex))
                mode = 'check'
                if pattern is direct:
                    mode = 'run'
                elif pattern is BYTECODE:
                    if path.parent.name != 'bytecode':
                        continue
                    if concat(match[1]) == 'native-call':
                        continue  # This test injects a host function.
                    text = cli_entry_point(text)
                    mode = 'run'
                elif pattern is NUMERIC:
                    prefix, _, result = text.rpartition('return ')
                    # The VM test harness supports a top-level return. Expose
                    # this value on stdout in both CLI implementations.
                    text = prefix + 'print(' + result.removesuffix(';') + ');'
                    mode = 'run'
                elif pattern is SOURCE:
                    if concat(match[1]) in RUN_NAMES:
                        mode = 'run'
                line = source.count('\n', 0, match.start()) + 1
                yield f'{path.relative_to(root)}:{line}', mode, text


def invoke(binary, mode, file):
    flags = ['--diagnostic-format', 'json'] if mode == 'check' else []
    completed = subprocess.run([binary, mode, file, '--no-color', *flags],
                               cwd=file.parent, text=True, capture_output=True, timeout=600 if mode == 'run' else 75)
    try:
        diagnostics = json.loads(completed.stderr).get('diagnostics', [])
    except (ValueError, AttributeError):
        diagnostics = []
    errors = [d.get('code', '') for d in diagnostics if d.get('severity') == 'error']
    if mode == 'run' and completed.returncode:
        # Best-practice K26xx warnings can precede the runtime error.
        errors = [code for code in re.findall(r'\bK[A-Z]*[0-9]{4}\b', completed.stderr)
                  if not re.fullmatch(r'K26[0-9]{2}', code)][:1]
    return completed.returncode, completed.stdout, errors, completed.stderr


def cli_source(source: str) -> str:
    # fc361b3's parser-only fixture checks the shape of the declaration.
    # Supply the missing parent for semantic checking on both sides.
    if source == 'intf Named<T> extends Base { name?: str; value: T; (a: int): str; [key: str]: int; }':
        return 'intf Base {}\n' + source
    # The old optional-member fixture used a default-private field. Both
    # compilers must accept omission of the optional member with a public one.
    if source == ('intf WithOptional { required: int; optional?: str; } '
                  'class Slim implements WithOptional { required: int = 0; }'):
        return source.replace('required: int = 0;', 'public required: int = 0;')
    return source


def recorded_cases():
    for item in json.loads(Path(__file__).with_name('reference_cases.json').read_text(encoding='utf-8')):
        yield item['origin'], item['mode'], cli_source(item['source']), (item['exit'], item['stdout'], item['codes'])


def live_cases(root, reference, file):
    for origin, mode, source in cases(root):
        source = cli_source(source)
        file.write_text(source, encoding='utf-8')
        if mode == 'run' and invoke(reference, 'check', file)[0]:
            mode = 'check'
        yield origin, mode, source, invoke(reference, mode, file)[:3]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', nargs='?', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--reference-tree', type=Path)
    args = parser.parse_args()
    if args.reference_tree and not args.reference:
        parser.error('--reference-tree requires the reference CLI')
    candidate = args.candidate.resolve()
    failures = []
    counts = {'run': 0, 'check': 0}
    with tempfile.TemporaryDirectory(prefix='ky-legacy-') as directory:
        file = Path(directory) / 'main.ky'
        fixtures = recorded_cases()
        if args.reference_tree:
            fixtures = live_cases(args.reference_tree.resolve(), args.reference.resolve(), file)
        for origin, mode, source, expected in fixtures:
            file.write_text(source, encoding='utf-8')
            if args.reference and not args.reference_tree:
                expected = invoke(args.reference.resolve(), mode, file)[:3]
            ref_rc, ref_out, ref_codes = expected
            rc, out, codes, detail = invoke(candidate, mode, file)
            counts[mode] += 1
            same_exit = ref_rc == rc if mode == 'run' else (ref_rc == 0) == (rc == 0)
            if not same_exit or ref_out != out or ref_codes and ref_codes[0] not in codes:
                failures.append(f'{origin} {mode}: reference {ref_rc} {ref_out!r} {ref_codes}, '
                                f'candidate {rc} {out!r} {codes}\n  {source[:200]}\n  {detail[:250]}')
    print(f"Compared {counts['check']} checks and {counts['run']} executions")
    if not sum(counts.values()):
        raise SystemExit('No reference cases found')
    if failures:
        raise SystemExit('\n'.join(failures))


if __name__ == '__main__':
    main()
