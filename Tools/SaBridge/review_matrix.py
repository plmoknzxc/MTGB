"""Deterministic two-seat sample decks and trace audit for a reviewed SA wave.

Run prepare, replay the TSVs via replay_limited.py on each platform, then verify.
Trace matches are extra integration evidence, never a substitute for an effect test.
"""
from collections import Counter
from pathlib import Path
import argparse
import hashlib
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
import json
import random
import sys


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def samples(cards, printings, seed):
    keys = {}
    for key,name in printings.items():
        keys.setdefault(name,key)
    names = sorted(cards)
    if not names:
        raise ValueError("No trial additions")
    random.Random(seed).shuffle(names)
    names.extend(names[i % len(cards)] for i in range(-len(names) % 8))
    for start in range(0,len(names),8):
        block=names[start:start+8]
        seats=[]
        for seat in range(2):
            spells=Counter(keys[n] for n in block[seat*4:seat*4+4])
            seats.append([f"{seat+1} main {keys['Mana Confluence']} 20"]+
                         [f"{seat+1} main {key} {count*6}" for key,count in spells.items()])
        yield "\n".join(seats[0]+seats[1])+"\n"," ".join(keys[n] for n in block)


def followups(missing, rows):
    # Expensive spells can miss every opening draw in mixed decks.
    keys = {name:key for key,name in rows.items()}
    for name in sorted(missing):
        decks = [{name:12, "Mana Confluence":27, "Memnite":4},
                 {"Mana Confluence":22, "Runeclaw Bear":12, "Memnite":8}]
        yield "".join(f"{seat} main {keys[card]} {copies}\n" for seat,deck in enumerate(decks,1)
                      for card,copies in deck.items()), keys[name]


def slow_followups(missing, rows):
    # Leave time to make nine land drops without paying life for generic mana.
    keys = {name:key for key,name in rows.items()}
    for name in sorted(missing):
        decks = [{name:12, "Mana Confluence":15, "Swamp":16},
                 {"Plains":35, "Memnite":5}]
        yield "".join(f"{seat} main {keys[card]} {copies}\n" for seat,deck in enumerate(decks,1)
                      for card,copies in deck.items()), keys[name]


def validate_logs(folder,index,watch,seeds):
    traces=[]
    for platform in ("win","linux"):
        lines=(folder/f"{platform}{index}.txt").read_text(encoding="utf8").splitlines()
        if [line.split()[:2] for line in lines] != [[str(seed),side] for seed in seeds for side in ("normal","reversed")]:
            raise ValueError(f"Missing or out-of-order samples for {platform} {index}")
        traces.append(lines)
    if traces[0]!=traces[1]:
        raise ValueError(f"Different seat, decision or result for sample {index}")
    seen=set()
    for line in traces[0]:
        prefix,observed=line.rsplit(' {"stack"',1)
        if len(bytes.fromhex(prefix.split()[-1]))!=32:
            raise ValueError("Missing trace hash")
        public=json.loads('{"stack"'+observed)
        seen.update(public['stack']+public['battlefield'])
    if not seen<=set(watch.split()):
        raise ValueError("Unwatched printing in trace")
    return seen


def replay(folder,platform,index,worker,watch,seeds):
    path=folder/f"{platform}{index}.txt"
    script=Path(__file__).with_name("replay_limited.py")
    if platform=="linux" and os.name=="nt":
        root=script.parents[2]
        command=["wsl.exe","-d","Ubuntu","--exec","env",
                 "MTGB_SA_WORKER="+worker.relative_to(root).as_posix(),"python3"]
        sample=(folder/f"pair{index}.tsv").relative_to(root)
        script=script.relative_to(root)
    else:
        command=[sys.executable]
        sample=folder/f"pair{index}.tsv"
    command+=["-B","-X","utf8",script.as_posix(),sample.as_posix(),"--seeds",*map(str,seeds),"--watch",*watch.split()]
    env=dict(os.environ,MTGB_SA_WORKER=str(worker))
    with path.open('wb') as stream:
        subprocess.run(command,stdout=stream,env=env,cwd=Path(__file__).resolve().parents[2],check=True)


def matrix(root,batch,prepare=False,jobs=0):
    folder=root/f'wave{batch}'
    folder.mkdir(exist_ok=True)
    workers=root.parent/'sa-check-current'
    win,linux=workers/f'worker{batch}',workers/f'linux{batch}'
    trials=[root/f'batch{i}'/'trial.json' for i in (batch-1,batch)]
    old,new=[json.loads(p.read_bytes())['cards'] for p in trials]
    if not old.items()<=new.items():
        raise ValueError("Earlier scripts changed")
    additions=new.keys()-old.keys()
    rows={}
    hashes={}
    for engine,worker in [('win',win/'mtgb-sa.exe'),('linux',linux/'mtgb-sa')]:
        table=worker.with_name('printings.tsv')
        header,body=table.read_bytes().split(b'\n',1)
        _,exe_sha,data_sha=header.decode().strip().split('\t')
        if digest(worker)!=exe_sha.lower() or hashlib.sha256(body).hexdigest()!=data_sha.lower():
            raise ValueError(f'Stale table for {engine}')
        lines=body.decode().splitlines()
        by_key=dict(line.split('\t') for line in lines)
        if len(by_key)!=len(lines):
            raise ValueError('Duplicate printing key')
        if rows and by_key!=rows:
            raise ValueError('Printing mismatch between workers')
        rows=by_key
        hashes[engine]=digest(worker)
    seen=set()
    seeds=[819,712,900,4900]
    logs={}
    def run(pairs):
        with ThreadPoolExecutor(jobs) as pool:
            tasks=[pool.submit(replay,folder,side,i,worker,watch,seeds)
                   for i,(_,watch) in pairs
                   for side,worker in (("win",win/"mtgb-sa.exe"),("linux",linux/"mtgb-sa"))]
            for task in tasks:
                task.result()
        if hashes!=dict(win=digest(win/'mtgb-sa.exe'),linux=digest(linux/'mtgb-sa')):
            raise ValueError("Worker replaced during replay")
    def process(pairs):
        if prepare or jobs:
            for i,(pair,watch) in pairs:
                (folder/f"pair{i}.tsv").write_text(pair,encoding="utf8")
                (folder/f"watch{i}.txt").write_text(watch,encoding="utf8")
            if prepare:
                return
            run(pairs)
        for i,(pair,watch) in pairs:
            verify(i,pair,watch)

    def verify(i,pair,watch):
        for filename,text in [(f'pair{i}.tsv',pair),(f'watch{i}.txt',watch)]:
            path=folder/filename
            if path.read_text(encoding='utf8')!=text:
                raise ValueError(f'Wrong pairing: {path}')
        if not prepare:
            seen.update(rows[k] for k in validate_logs(folder,i,watch,seeds))
            for side in ('win','linux'):
                name=f'{side}{i}.txt'
                path=folder/name
                if path.stat().st_mtime_ns < (win/'mtgb-sa.exe' if side=='win' else linux/'mtgb-sa').stat().st_mtime_ns:
                    raise ValueError('Old replay: '+name)
                logs[name]=digest(path)
    pairs=list(enumerate(samples(additions,rows,batch)))
    process(pairs)
    if prepare:
        return len(pairs)
    extra=list(enumerate(followups(additions-seen,rows),len(pairs)))
    if extra:
        process(extra)
    if seen != additions:
        slow = list(enumerate(slow_followups(additions-seen, rows), len(pairs)+len(extra)))
        process(slow)
        extra.extend(slow)
    if seen!=additions:
        raise ValueError(f'Missing public appearances: {sorted(additions-seen)}')
    summary=dict(trial=digest(trials[1]),workers=hashes,names=len(seen),games=(len(pairs)+len(extra))*2*len(seeds),supplemental=len(extra),seeds=seeds,logs=logs)
    (folder/'mixed-verified.json').write_text(json.dumps(summary,sort_keys=True,indent=2),encoding='utf8')
    return summary['names'],summary['games']


if __name__=='__main__':
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("batch",type=int)
    mode=cli.add_mutually_exclusive_group()
    mode.add_argument("--prepare",action="store_true")
    mode.add_argument("--run",type=int,choices=range(1,7),default=0,help="Concurrent local replays before verification")
    args=cli.parse_args()
    print(matrix(Path(__file__).resolve().parents[2]/'.tools/sa-plan',args.batch,args.prepare,args.run))
