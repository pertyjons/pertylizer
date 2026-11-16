from pathlib import Path
import subprocess, json, hashlib, time
root=Path('.codex/checkpoints/phase10b-2026-11-05/replacement-inventory')
gate=root/'gate'; gate.mkdir(exist_ok=True)
commands=[r['command'] for r in json.loads(Path('.codex/checkpoints/phase10b-2026-11-05/phase-exit/gate/results.json').read_text())]
raw=subprocess.check_output(['git','status','--porcelain','--untracked-files=all','-z']).decode().split('\0')
paths=sorted({line[3:] for line in raw if line and not line[3:].startswith('.codex/') and Path(line[3:]).is_file()})
(root/'gate-scope.json').write_text(json.dumps(paths,indent=2)+'\n')
def hashes():return {p:hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in paths}
initial=hashes(); (root/'gate-start-hashes.json').write_text(json.dumps(initial,indent=2)+'\n')
results=[]
for i, command in enumerate(commands):
    print(f'{i+1}/{len(commands)} {command}',flush=True)
    start=time.monotonic()
    with (gate/f'{i:02}.log').open('w') as log:
        run=subprocess.run(command,shell=True,stdout=log,stderr=subprocess.STDOUT)
    result={'command':command,'exit':run.returncode,'seconds':round(time.monotonic()-start,2),'unchanged':hashes()==initial}
    results.append(result);(gate/'results.json').write_text(json.dumps(results,indent=2)+'\n')
    print(result,flush=True)
    if run.returncode or not result['unchanged']:raise SystemExit(1)
(root/'gate-end-hashes.json').write_text(json.dumps(hashes(),indent=2)+'\n')
print('COMPLETE: all required commands passed against unchanged scope',flush=True)
