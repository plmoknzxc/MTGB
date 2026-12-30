"""Prepare isolated diagnostics for a frozen cohort. Never install in a runtime."""
import argparse
import hashlib
import json
import re
from pathlib import Path

from review_groups import read_rows


def definition_name(line):
    return json.JSONDecoder().raw_decode(line.rsplit(', name: ', 1)[1])[0]


def simple_tokens(defs):
    """Reuse only unambiguous leaf templates. Rules text belongs to the new source."""
    found = {}
    for line in defs:
        token = line.partition(', token: ')[2].partition(', name: ')[0]
        prefix, _, tail = token.partition(', rule: ')
        key = re.match(r'Some\(TokenSpec \{ key: "(\w+)",', prefix)
        if key and tail.endswith(', child: None })') and 'child: Some' not in tail:
            found.setdefault(key[1], set()).add(prefix)
    return {k: next(iter(v)) for k, v in found.items() if len(v) == 1}


def catalog(cache, rows, scripts, texts, reuse_tokens=False):
    """Keep complete metadata for staged sources, stub only unadmitted definitions."""
    head, *defs, end = (cache / 'mtgb-cards.rs').read_text(encoding='utf8').splitlines()
    if (head, end) != ('&[', ']'):
        raise ValueError('Unknown generated catalog format')
    lines = (cache / 'mtgb-printings.tsv').read_text(encoding='utf8').splitlines()
    keys = dict(line.split('\t') for line in lines)
    existing = set(keys.values())
    if len(keys) != len(lines) or len(existing) != len(defs) or set(map(definition_name, defs)) != existing:
        raise ValueError('Inconsistent staged definitions')
    names = {r['英文名'] for r in rows}
    if len(names) != len(rows) or names != scripts.keys():
        raise ValueError('Duplicate or missing candidate')

    def literal(s):
        return json.dumps(s, ensure_ascii=False)

    tokens = simple_tokens(defs) if reuse_tokens else {}
    for row in rows:
        name = row['英文名']
        if hashlib.sha256(scripts[name].encode()).hexdigest() != row['脚本指纹']:
            raise ValueError('Stale script: ' + name)
        if name in existing:
            continue
        key = row['候选印刷标识'].split('; ')[0]
        if not key or key in keys:
            raise ValueError('Missing or colliding printing: ' + key)
        keys[key] = name
        lines.append(key + '\t' + name)
        label = literal(texts.get(name, '').replace('\\n','\n'))
        refs = re.findall(r'\bTokenScript\$ (\w+)(?= |$)', scripts[name], re.M)
        token = 'None'
        if len(refs) == 1 and refs[0] in tokens:
            token = tokens[refs[0]] + ', rule: ' + label + ', child: None })'
        defs.append('Printing { copy_rules: ' + label + ', chain: None, self_trigger: ' + label +
                    ', aura: None, damage: "", activation: None, modal: None, removal: "", pump: None, token: ' + token + ', name: ' +
                    literal(name) + ', zh: ' + literal(row['中文名']) + ', script: ' + literal(scripts[name]) +
                    ', target_text: "", payment: "", alternate: false, draw_activation: None, mana_risk: None },')
    # Sorting Rust source text reverses some prefix pairs, e.g. Ambush / Ambush Wolf.
    defs.sort(key=definition_name)
    if list(map(definition_name, defs)) != sorted(existing | names):
        raise ValueError('Wrong ordered table')
    return {'diagnostic.rs': ('&[\n'+'\n'.join(defs)+'\n]').encode(),
            'diagnostic.tsv': ('\n'.join(sorted(lines))+'\n').encode(),
            'diagnostic.rs.faces': (cache/'mtgb-cards.rs.faces').read_bytes()}


def prepare(base, batch, cache, reuse_tokens=False):
    from modular import localized
    wave = base / f'wave{batch}'
    output = wave / 'extended'
    trial = json.loads((base / f'batch{batch}' / 'trial.json').read_bytes())
    staged = (base.parent / f'sa-check-current/worker{batch}/printings.tsv').read_bytes().split(b'\n', 1)[1]
    if (cache/'mtgb-printings.tsv').read_bytes() != staged:
        raise ValueError('Build cache and staged batch differ')
    scripts = json.loads((wave / 'raw.json').read_bytes())
    rows = read_rows(wave / 'input.csv')
    for row in rows:
        if trial['cards'].get(row['英文名'], row['脚本指纹']) != row['脚本指纹']:
            raise ValueError('Trial script differs')
    output.mkdir(exist_ok=True)
    for name, data in catalog(cache, rows, scripts, localized(), reuse_tokens).items():
        path = output / name
        if not path.exists():
            path.write_bytes(data)
        elif path.read_bytes().replace(b'\r\n', b'\n') != data.replace(b'\r\n', b'\n'):
            raise ValueError(f'Changed diagnostic file: {path}')
    print(len(rows), 'diagnostic candidates')


def classify(row, diagnostic):
    if (row['脚本指纹'] != diagnostic['脚本指纹'] or row['编号'] != diagnostic['编号']
            or diagnostic['受检印刷'] not in row['候选印刷标识'].split('; ')):
        raise ValueError('Mismatched diagnostic: ' + row['英文名'])
    if row['需复核的基础动作']:
        return '基础动作复查'
    return {'中断': '隔离中断', '未出场': '未出场', '已出场': '待专项验证'}[diagnostic['隔离对局']]


def recheck(base, batch, jobs=0):
    """Independently repeat interrupted pairs. Keep the first result, including failures."""
    from review_groups import write_rows
    from review_probe import diagnose
    ext = base / f'wave{batch}' / 'extended'
    worker, keys = ext / 'isolated.exe', ext / 'diagnostic.tsv'
    queue = base / f'batch{batch-1}' / f'第{batch-1}批分组剩余.csv'
    retry = ext / 'retry'
    diagnose(ext / 'probe', queue, worker, keys, 1, False,
             retry if (retry / 'probes.jsonl').is_file() else None)
    original = {r['英文名']: r for r in read_rows(queue)}
    issues = [r for r in read_rows(ext / 'probe/隔离对局排查.csv') if r['隔离对局'] == '中断']
    if not issues:
        print('No interrupted pairs')
        return
    checked = []
    for seed in sorted({r['对局种子'] for r in issues}):
        if seed not in {'819', '712'}:
            raise ValueError('Unexpected seed')
        source = ext / f'interrupted-{seed}.csv'
        folder = ext / f'recheck-{seed}'
        subset = [r for r in issues if r['对局种子'] == seed]
        write_rows(source, [original[r['英文名']] for r in subset])
        diagnose(folder, source, worker, keys, jobs or 1, bool(jobs), retry=seed == '712')
        by_name = {r['英文名']: r for r in read_rows(folder / '隔离对局排查.csv')}
        for row in subset:
            result = by_name[row['英文名']]
            deck = f"deck{int(row['编号'])-1}.tsv"
            primary = retry if seed == '712' else ext / 'probe'
            if ((primary / deck).read_bytes() != (folder / deck).read_bytes()
                    or result['受检印刷'] != row['受检印刷'] or result['对局种子'] != seed):
                raise ValueError('Recheck setup changed for ' + row['英文名'])
            same = result['隔离对局'] == '中断' and result['诊断'] == row['诊断']
            row.update(独立复测='同类中断' if same else '需单独比对', 复测诊断=result['诊断'],
                       复测牌组=f'{folder.name}/{deck}')
            checked.append(row)
    dest = base / f'batch{batch}' / f'第{batch}批中断复现.csv'
    write_rows(dest, sorted(checked, key=lambda r: int(r['编号'])))
    print(sum(r['独立复测']=='同类中断' for r in checked), '/', len(issues))


def compare_fields(pending, passed, scripts):
    """Find an executed example of the requested field, never infer a passing result."""
    from collections import Counter, defaultdict
    from mechanic_plan import split

    index = defaultdict(list)
    for row in passed:
        name = row['英文名']
        if hashlib.sha256(scripts[name].encode()).hexdigest() != row['脚本指纹']:
            raise ValueError('Stale reference: ' + name)
        parts = Counter(split(scripts[name]) or ())
        for part in parts:
            index[' '.join(part)].append((name, parts))

    def describe(diff):
        return ' / '.join(' '.join(k) + (f' ×{v}' if v > 1 else '') for k, v in sorted(diff.items()))

    for row in pending:
        name, field = row['英文名'], row['匹配字段']
        parts = Counter(split(scripts[name]) or ())
        if not field or field not in index or not any(' '.join(p) == field for p in parts):
            continue
        # Retain repeated effects. Minimize the difference, break ties by name.
        peer, ref = min(index[field], key=lambda item: (
            sum((parts - item[1]).values()) + sum((item[1] - parts).values()), item[0]))
        yield dict(编号=row['编号'], 中文名=row['中文名'], 英文名=name, 同字段参照=peer,
                   匹配字段=field, 本牌多出的字段=describe(parts-ref), 参照多出的字段=describe(ref-parts),
                   隔离对局=row['隔离对局'], 需核对=row['下一步'])


def report(base, batch, compare=False):
    """Revalidate the recorded evidence. Never infer an effect from a public appearance."""
    import review_groups
    from review_matrix import digest, matrix
    from review_probe import diagnose

    wave = base / f'wave{batch}'
    out = base / f'batch{batch}'
    ext = wave / 'extended'
    worker = ext / 'isolated.exe'
    queue = base / f'batch{batch-1}' / f'第{batch-1}批分组剩余.csv'
    review_groups.resume(base, batch)
    matrix(base, batch, False, 0)
    review_groups.report(base, batch)
    retry = ext / 'retry'
    diagnose(ext / 'probe', queue, worker, ext / 'diagnostic.tsv', 1, False,
             retry if (retry / 'probes.jsonl').is_file() else None)
    records = read_rows(ext / 'probe/隔离对局排查.csv')
    pending = read_rows(out / f'第{batch}批分组剩余.csv')
    passed = read_rows(out / f'第{batch}批逐牌核验.csv')
    checks = json.loads((wave / 'strings.json').read_bytes())
    mixed = json.loads((wave / 'mixed-verified.json').read_bytes())
    if (checks['issues'] or checks['trial_sha256'] != digest(out / 'trial.json')
            or checks['worker_sha256'] != mixed['workers']['win']
            or set(checks['frames']) != {r['英文名'] for r in passed}
            or any(count < 1 for count in checks['frames'].values())):
        raise ValueError('Incomplete or stale language audit')
    scripts = json.loads((wave / 'raw.json').read_bytes())
    by_name = {r['英文名']: r for r in records}
    notes = wave / 'review-notes.json'
    hints = {}
    if notes.is_file():
        hints = json.loads(notes.read_bytes())
        if (hints['worker'] != digest(worker)
                or hints['probe'] != json.loads((wave / 'actions.json').read_bytes())['probe_sha256']):
            raise ValueError('Stale diagnostic notes')
    buckets = {}
    for row in pending:
        name = row['英文名']
        d = by_name[name]
        kind = classify(row, d)
        if hashlib.sha256(scripts[name].encode()).hexdigest() != row['脚本指纹']:
            raise ValueError('Stale source: ' + name)
        row.update(复查分类=kind, 隔离对局=d['隔离对局'], 受检印刷=d['受检印刷'], 对局种子=d['对局种子'],
                   诊断=hints.get('notes', {}).get(row['脚本指纹'], d['诊断']),
                   下一步=hints.get('steps', {}).get(row['匹配字段'], row['下一步']),
                   脚本原文=scripts[name].partition('Oracle:')[2].strip())
        buckets.setdefault(kind, []).append(row)
    review_groups.write_rows(out / f'第{batch}批逐牌复查.csv', pending)
    for kind, rows in buckets.items():
        review_groups.write_rows(out / f'第{batch}批{kind}明细.csv', rows)
    if compare:
        refs = list(compare_fields(pending, passed, scripts))
        if refs:
            review_groups.write_rows(out / f'第{batch}批同字段参照.csv', refs)
        print(len(refs), 'references only')
    print({kind: len(rows) for kind, rows in buckets.items()}, sum(checks['frames'].values()), 'frames')


def stress_pending(base, batch, jobs):
    """Preserve the original cohort and isolate additional interruptions on new decks."""
    from review_groups import write_rows
    from review_probe import diagnose

    ext = base / f"wave{batch}" / "extended"
    out = base / f"batch{batch}"
    worker, keys = ext / "isolated.exe", ext / "diagnostic.tsv"
    queue = out / f"第{batch}批待专项验证明细.csv"
    rows = read_rows(out / f"第{batch}批逐牌复查.csv")
    eligible = [r for r in rows if r["复查分类"] == "待专项验证"]
    if eligible != read_rows(queue) or len({r["编号"] for r in rows}) != len(rows):
        raise ValueError("Changed pending cohort")
    folder = ext / "stress"
    diagnose(folder, queue, worker, keys, jobs or 1, bool(jobs), stress=True)
    additional = {r["编号"]: r for r in read_rows(folder / "隔离对局排查.csv")}
    issues = [r for r in eligible if additional[r["编号"]]["隔离对局"] == "中断"]
    repeats = {}
    if issues:
        subset = ext / "stress-interrupted.csv"
        write_rows(subset, issues)
        repeat = ext / "stress-repeat"
        diagnose(repeat, subset, worker, keys, jobs or 1, bool(jobs), stress=True)
        repeats = {r["编号"]: r for r in read_rows(repeat / "隔离对局排查.csv")}
    original = {r["编号"]: r for r in read_rows(out / f"第{batch}批中断复现.csv")} if any(
        r["隔离对局"] == "中断" for r in rows) else {}
    for row in rows:
        i = row["编号"]
        more = additional.get(i)
        source = more or row
        again = repeats.get(i) if more else original.get(i)
        state = "待专项验证"
        if source["隔离对局"] == "中断":
            if not again or any(source[k] != again[k] for k in ("脚本指纹", "英文名", "受检印刷", "对局种子")):
                raise ValueError("Mismatched repeat: " + row["英文名"])
            same = (again["隔离对局"] == "中断" and again["诊断"] == source["诊断"]
                    if more else again["独立复测"] == "同类中断")
            state = "同类中断" if same else "需单独比对"
        if more and any(more[k] != row[k] for k in ("英文名", "脚本指纹", "受检印刷")):
            raise ValueError("Changed interaction card: " + row["英文名"])
        row.update(补测种子=more["对局种子"] if more else "", 补测诊断=more["诊断"] if more else "",
                   补测出场=more["隔离对局"] if more else "首轮中断，已单独复现",
                   复测结论=state, 复测牌组=(f"stress-repeat/deck{int(i)-1}.tsv" if more else
                                     again["复测牌组"]) if again else "")
    write_rows(out / f"第{batch}批综合复查.csv", rows)
    print(len(rows), "pending,", len(eligible), "interaction probes,", len(issues), "additional interruptions")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=int)
    parser.add_argument("--cache",type=Path,default=Path('.tools/sa-check-current/build-cache'))
    parser.add_argument('--report', action='store_true', help='Audit a resumed wave and separate pending cases')
    parser.add_argument('--reuse-tokens', action='store_true', help='Attach unambiguous staged leaf tokens to diagnostic sources')
    parser.add_argument('--recheck', type=int, choices=range(7), metavar='JOBS',
                        help='Reproduce interrupted pairs in 1–6 sessions, or audit existing repeats with 0')
    parser.add_argument('--compare', action='store_true', help='Compare pending fields with verified cases in this batch')
    parser.add_argument("--stress", type=int, choices=range(7), metavar="JOBS",
                        help="Run extra pending interactions and repeat interruptions, or audit with 0")
    args = parser.parse_args()
    if args.stress is not None and (args.report or args.recheck is not None or args.reuse_tokens):
        parser.error("--stress must run separately after --report")
    if args.compare and (not args.report or args.recheck is not None):
        parser.error('--compare requires --report alone')
    base = Path(__file__).resolve().parents[2]/'.tools/sa-plan'
    if args.stress is not None:
        stress_pending(base, args.batch, args.stress)
    elif args.recheck is not None:
        recheck(base, args.batch, args.recheck)
    elif args.report:
        report(base, args.batch, args.compare)
    else:
        prepare(base, args.batch, args.cache, args.reuse_tokens)
