"""Prepare an unwind-enabled wasm32 standard library for repeated ky builds."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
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
        subprocess.run(['cargo', 'build', '--target', target, '--target-dir', 'target',
                        '-Zbuild-std=std,panic_unwind'], cwd=root, env=env, check=True)
        deps = root / 'target' / target / 'debug' / 'deps'
        destination.mkdir(parents=True)
        for lib in deps.glob('*.rlib'):
            if not lib.name.startswith('libkyna_std_probe-'):
                shutil.copyfile(lib, destination / lib.name)


if __name__ == '__main__':
    main()
