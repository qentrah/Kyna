"""Prepare an unwind-enabled wasm32 standard library for repeated ky builds."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    target = 'wasm32-unknown-unknown'
    destination = args.output.resolve() / 'lib' / 'rustlib' / target / 'lib'
    if destination.exists():
        parser.error('choose a new output directory for this toolchain')
    with tempfile.TemporaryDirectory(prefix='kyna-std-') as temp:
        root = Path(temp)
        (root / 'Cargo.toml').write_text(
            "[package]\nname='kyna_std_probe'\nversion='0.0.0'\nedition='2021'\n"
            "[workspace]\n[lib]\npath='probe.rs'\n[profile.dev]\ndebug=0\n"
        )
        (root / 'probe.rs').write_text('pub fn probe() {}')
        env = dict(os.environ, RUSTC_BOOTSTRAP='1',
                   RUSTFLAGS='-Awarnings -Cpanic=unwind -Ctarget-feature=+exception-handling')
        env.pop('CARGO_ENCODED_RUSTFLAGS', None)
        # Cargo can place intermediate libraries outside --target-dir.
        build = subprocess.run(
            ['cargo', 'build', '--target', target, '--target-dir', 'target',
             '--message-format=json-render-diagnostics', '-Zbuild-std=std,panic_unwind'],
            cwd=root, env=env, check=True, stdout=subprocess.PIPE, text=True,
        )
        libraries: dict[str, Path] = {}
        for line in build.stdout.splitlines():
            event = json.loads(line)
            if event['reason'] != 'compiler-artifact' or event['target']['name'] == 'kyna_std_probe':
                continue
            for name in event['filenames']:
                if name.endswith('.rlib'):
                    libraries[event['target']['name']] = Path(name)
        if 'std' not in libraries:
            parser.error('Cargo did not report a wasm32 standard library')
        destination.mkdir(parents=True)
        for lib in libraries.values():
            shutil.copyfile(lib, destination / lib.name)

        # Check the installed sysroot with the same flags as the Wasm backend.
        subprocess.run(
            ['rustc', '--sysroot', args.output.resolve(), '--target', target,
             '-Awarnings', '-Cpanic=unwind', '-Ctarget-feature=+exception-handling',
             '--crate-type=cdylib', 'probe.rs', '-o', 'probe.wasm'],
            cwd=root, check=True,
        )


if __name__ == '__main__':
    main()
