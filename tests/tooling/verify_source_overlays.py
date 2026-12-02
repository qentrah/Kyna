#!/usr/bin/env python3
"""Require checker import contracts and actual source spans to use unsaved module content."""
import json,pathlib,subprocess,sys,tempfile
ky=str(pathlib.Path(sys.argv[1]).resolve())
with tempfile.TemporaryDirectory() as directory:
    root=pathlib.Path(directory);main=root/'main.ky';dep=root/'dep.ky';overlay=root/'overlay.toml'
    main.write_text('import { value } from "./dep.ky"; var result: int = value;')
    dep.write_text('export var value = 42;')
    overlay.write_text('[[source]]\npath = '+json.dumps(str(dep))+'\ncontent = '+json.dumps('export var value = "unsaved";')+'\n')
    def run(extra):return subprocess.run([ky,'check',str(main),'--diagnostic-format','json',*extra],capture_output=True,text=True)
    assert run([]).returncode==0
    r=run(['--source-overlay',str(overlay)]);assert r.returncode==1,(r.stdout,r.stderr)
    diagnostics=json.loads(r.stderr)['diagnostics'];assert any('int' in d['message'] for d in diagnostics)
    assert run([]).returncode==0,'overlay contracts must not poison disk-source cache'
    dep.write_text('export var value = 42;')
    overlay.write_text('[[source]]\npath = '+json.dumps(str(dep))+'\ncontent = '+json.dumps('export var value: int = "wrong";')+'\n')
    r=run(['--source-overlay',str(overlay)]);assert r.returncode!=0
    diagnostics = json.loads(r.stderr)['diagnostics']
    # Windows canonical paths may have a verbatim prefix. Compare file identity
    # and verify the diagnostic highlights the binding in the unsaved dependency.
    assert any(
        d['code'] == 'KSEM1505'
        and pathlib.Path(d['file']).is_file()
        and dep.samefile(d['file'])
        and d['range']['bytes'] == {'start': 11, 'end': 16}
        for d in diagnostics
    ), diagnostics
    overlay.write_text('[[source]\n')
    r=run(['--source-overlay',str(overlay)])
    assert r.returncode==2
    payload=json.loads(r.stderr)
    assert payload['schema']=='kyna.diagnostic/v1'
    assert payload['diagnostics'][0]['code']=='KCLI1002',payload
    assert payload['diagnostics'][0]['category']=='usage',payload
print('Unsaved dependency overlay checks passed')
