"""Carry the two SA review queues across a locally verified batch without renumbering."""
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path
import sys


def load(path):
    return json.loads(path.read_bytes())


def partition(pending, exceptions, previous, current):
    def indexed(rows):
        by_name = {r['英文名']: r for r in rows}
        if len(rows) != len(by_name) or len({int(r['编号']) for r in rows}) != len(rows):
            raise ValueError('Duplicate card name or cohort index')
        return by_name
    all_rows = indexed(pending)
    retry = indexed(exceptions)
    for name, row in retry.items():
        if row != all_rows.get(name):
            raise ValueError('Mismatched exception identity: ' + name)
    for key in ('cards', 'checks'):
        if any(current[key].get(n) != v for n,v in previous[key].items()):
            raise ValueError('Earlier approval changed: ' + key)
    new = current['cards'].keys() - previous['cards'].keys()
    if not new <= all_rows.keys() or all_rows.keys() & previous['cards'].keys():
        raise ValueError('Approval outside the pending cohort')
    passed, queue, separate = [], [], []
    for name, row in all_rows.items():
        if name in new:
            if current['cards'][name] != row['脚本指纹']:
                raise ValueError('Changed script: ' + name)
            passed.append(row.copy())
        elif name in retry:
            separate.append(row)
        else:
            queue.append(row)
    return passed, queue, separate


def report(base, number):
    def folder(k):
        return base/f'batch{k}'
    def file(k, label):
        return folder(k)/f'第{k}批{label}.csv'
    def rows(label):
        with file(number-1,label).open(encoding='utf-8-sig',newline='') as f:
            return list(csv.DictReader(f))
    out = folder(number)
    previous = load(folder(number-1)/'trial.json')
    trial = load(out/'trial.json')
    passed, queue, separate = partition(rows('待专项验证'), rows('交互复查'), previous, trial)
    delta = verify_passed(base, number, passed, trial)
    for label, items in [('逐牌核验',passed),('优先队列',queue),('交互复查',separate),
                         ('待专项验证',sorted(queue+separate,key=lambda r:int(r['编号'])))]:
        with file(number,label).open('w',encoding='utf-8-sig',newline='') as f:
            writer=csv.DictWriter(f,fieldnames=list(items[0] if items else rows('待专项验证')[0]))
            writer.writeheader()
            writer.writerows(items)
    return len(passed), len(delta), len(queue), len(separate)


def verify_passed(base, number, passed, trial):
    """Require the same evidence for original and independently selected cohorts."""
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()
    out = base/f'batch{number}'
    receipt = load(out/'promoted.json')
    delta = load(out/'new-printings.json')
    names = {r['英文名'] for r in passed}
    plan = load(out/'plan.json')
    wave = base/f'wave{number}'
    traced = load(wave/'mixed-verified.json')
    strings = load(wave/'strings.json')
    fingerprint = digest(out/'trial.json')
    if (traced['trial'] != fingerprint or traced['names'] != len(names)
            or not traced['games'] or not traced['logs']
            or any(Path(path).name != path or digest(wave/path) != sha for path,sha in traced['logs'].items())):
        raise ValueError('Missing or stale two-seat evidence')
    if (strings['trial_sha256'] != fingerprint or set(strings['frames']) != names
            or any(count <= 0 for count in strings['frames'].values()) or strings['issues']
            or strings['worker_sha256'] != traced['workers']['win']):
        raise ValueError('Missing or stale text check')
    if (receipt['names'] != len(names) or receipt['printings'] != len(delta)
            or set(delta.values()) != names or not plan['tests_run']
            or plan['inventory_sha256'] != digest(out/'cards.jsonl')
            or any(plan[k] for k in ('lost_cases','missing_cases','missing_mechanic_cases'))):
        raise ValueError('Missing current engine evidence')
    for platform, exe in [('win','mtgb-sa.exe'),('linux','mtgb-sa')]:
        protocol = load(out/f'{platform}-protocol.json')
        proof = load(out/f'per-print-{platform}.json')
        scope = load(out/f'per-print-{platform}.scope.json')
        if (not protocol['passed'] or not protocol['unchanged'] or not protocol['exit_codes']
                or any(protocol['exit_codes'].values()) or proof['passed'] != delta
                or proof['worker'] != protocol['sha256'][exe] or scope['worker'] != proof['worker']
                or traced['workers'][platform] != proof['worker']
                or scope['scripts'] != {n:trial['cards'][n] for n in names}
                or scope['effects'].keys() & scope['identities'].keys()
                or scope['effects'] | scope['identities'] != delta or set(scope['effects'].values()) != names):
            raise ValueError('Missing protocol or printing evidence: ' + platform)
    cards = {c['name']:c for c in map(json.loads,(out/'cards.jsonl').open(encoding='utf8')) if c['name'] in names}
    copies = Counter(delta.values())
    keys = {n:set() for n in names}
    for key,n in delta.items():
        keys[n].add(key)
    for row in passed:
        name = row['英文名']
        if keys[name] != set(row['候选印刷标识'].split('; ')):
            raise ValueError('Incomplete printing coverage: ' + name)
        c = cards[name]
        if c['status'] != 'active' or not c['cases'] or c['script_sha256'] != row['脚本指纹']:
            raise ValueError('Mismatched engine case: '+name)
        row.update(引擎='SA', 专项验证='引擎及双端协议通过', 待验证项='', 后续处理='',
                   受检帧数=strings["frames"][name], 效果用例=' / '.join(c['cases']), 新增印刷数=copies[name],
                   核验路径=' | '.join(trial['checks'][name].get('paths',[])))
    return delta


if __name__ == '__main__':
    print(report(Path(__file__).resolve().parents[2]/'.tools/sa-plan',int(sys.argv[1])))
