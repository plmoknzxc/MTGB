"""Export exact-printing image URLs from the existing local Scryfall bulk cache."""
from catalog_reference import open_printings
from card_art_matching import matches_printing, source_name, source_printing
import argparse
import collections
import gzip
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output', type=Path, default=ROOT / 'Assets/StreamingAssets/CardArtSources.jsonl')
parser.add_argument('--extend-aliases-from', type=Path,
                    help='Preserve the existing index and add only missing, verified printing or name aliases.')
args = parser.parse_args()
output = args.output
existing = {}
if args.extend_aliases_from:
    with args.extend_aliases_from.open(encoding='utf8') as base:
        for line in base:
            key = json.loads(line)['key']
            if key in existing:
                raise ValueError(f'Duplicate entry in existing index: {key}')
            existing[key] = line.rstrip('\n')

catalog = collections.defaultdict(list)
with open_printings() as source:
    for line in source:
        card = json.loads(line)
        catalog[card['key']].append(card)
matches = collections.defaultdict(list)
targets = {}
for key, cards in catalog.items():
    if len(cards) != 1 or cards[0].get('ambiguous') or key in existing:
        continue
    origin = source_printing(key, catalog)
    if args.extend_aliases_from and origin == key and source_name(cards[0]) == cards[0]['name']:
        continue
    targets[origin] = key
with gzip.open(ROOT / '.tools/card-images/default-cards.jsonl.gz', 'rt', encoding='utf8') as source:
    for line in source:
        card = json.loads(line)
        key = targets.get(card.get('set', '').upper() + '/' + card.get('collector_number', ''))
        if key is None:
            continue
        target_card = catalog[key][0]
        if not matches_printing(target_card, card, catalog, allow_printed_names=False):
            continue
        if card.get('image_status') == 'placeholder':
            continue
        faces = [card] if card.get('image_uris') else card.get('card_faces', [])
        images = []
        for face in faces:
            uris = face.get('image_uris', {})
            images.append({k: uris.get(k, '') for k in ('small', 'normal', 'large')})
        if images and all(i['normal'].startswith('https://cards.scryfall.io/') for i in images):
            matches[key].append({'key': key, 'name': target_card['name'], 'language': card.get('lang', ''), 'faces': images})
output.parent.mkdir(parents=True, exist_ok=True)
temporary = output.with_suffix('.tmp')
with temporary.open('w', encoding='utf8', newline='\n') as target:
    for key in sorted(existing.keys() | matches.keys()):
        if key in existing:
            target.write(existing[key] + '\n')
        elif len(matches[key]) == 1:
            target.write(json.dumps(matches[key][0], ensure_ascii=False) + '\n')
temporary.replace(output)
print(f'Exported {sum(len(v)==1 for v in matches.values())} exact-printing image sources, kept {len(existing)}')
