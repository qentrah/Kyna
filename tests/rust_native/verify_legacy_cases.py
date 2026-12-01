"""Compare Kyna programs embedded in the reference C++ tests with the Rust CLI."""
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
    return text[:index] + ' fn fixtureResult():any {' + text[index:] + '} print(fixtureResult());'


def cases(root):
    for path in sorted((root / 'tests').glob('*/*.cpp')):
        # Embedding tests register functions and providers that do not exist
        # in the standalone reference CLI.
        if path.parent.name == "native":
            continue
        source = path.read_text(encoding='utf-8')
        for pattern in (SOURCE, LEX, NUMERIC, BYTECODE):
            for match in pattern.finditer(source):
                text = concat(match.group(match.lastindex))
                mode = 'check'
                if pattern is BYTECODE:
                    if path.parent.name != 'bytecode':
                        continue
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
                               cwd=file.parent, text=True, capture_output=True, timeout=75)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--reference-tree', type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    binaries = args.reference.resolve(), args.candidate.resolve()
    failures = []
    counts = {'run': 0, 'check': 0}
    with tempfile.TemporaryDirectory(prefix='ky-legacy-') as directory:
        file = Path(directory) / 'main.ky'
        for origin, mode, text in cases(args.reference_tree):
            file.write_text(text, encoding='utf-8')
            reference, candidate = (invoke(binary, mode, file) for binary in binaries)
            counts[mode] += 1
            ref_rc, ref_out, ref_codes, _ = reference
            rc, out, codes, detail = candidate
            same_exit = ref_rc == rc if mode == 'run' else (ref_rc == 0) == (rc == 0)
            if not same_exit or ref_out != out or ref_codes and ref_codes[0] not in codes:
                failures.append(f'{origin} {mode}: reference {ref_rc} {ref_out!r} {ref_codes}, '
                                f'candidate {rc} {out!r} {codes}\n  {text[:200]}\n  {detail[:250]}')
    print(f"Compared {counts['check']} checks and {counts['run']} executions")
    if failures:
        raise SystemExit('\n'.join(failures))


if __name__ == '__main__':
    main()
