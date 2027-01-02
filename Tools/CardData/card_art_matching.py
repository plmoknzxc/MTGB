"""Exact MTGB printing identities shared by the scan importer and URL exporter."""

import re
import unicodedata


def normal(value):
    return unicodedata.normalize('NFKC', value or '').replace('’', "'").replace('꞉', ':').casefold().strip()


def source_printing(key, catalog=()):
    code, number = key.split('/', 1)
    oversized = 'O' + code
    # These collector numbers include the oversized set code, e.g. HOP/OHOP33.
    if code in ('HOP', 'PC2', 'PCA') and number.startswith(oversized) and number[len(oversized):].isdigit():
        alias = oversized + '/' + number[len(oversized):]
    elif key == 'PUNK/PLA031':
        alias = 'OUNK/20241007'
    elif code in ('MB2', 'SLD', 'UNF') and re.fullmatch(r'F[0-9]+[ab]?' if code == 'UNF' else r'F[0-9]+', number):
        # Keep suffixes such as UNF/213a and 213b distinct.
        alias = code + '/' + number[1:]
    else:
        return key
    # A direct catalog entry always owns its original number.
    return key if alias in catalog else alias


_NAMES = {
    ('PUNK/PLA031', 'P-No Way Out'): 'No Way Out',
    ('WHO/585', 'Human-Time Lord Meta-Crisis'): 'Human—Time Lord Meta-Crisis',
    ('UNK/UR05', 'P-Joven and Chandler'): 'Joven and Chandler',
    ('UNK/UU11', "Where We're Going . . ."): "Where We're Going...",
    ('MB2/F621', 'Take a Trip to . . .'): 'Take a Trip to...',
}


def source_name(card):
    return _NAMES.get((card['key'], card['name']), card['name'])


def matches_printing(card, source, catalog, *, allow_printed_names=True):
    key = card['key']
    source_key = source['set'].upper() + '/' + source['collector_number']
    if source_key != source_printing(key, catalog):
        return False
    parts = source.get('card_faces') or []
    name = source_name(card)
    if source_key == key and name == card['name']:
        fields = ('name', 'printed_name', 'flavor_name') if allow_printed_names else ('name',)
        return normal(name) in {normal(part.get(field)) for part in [source, *parts] for field in fields}
    # Aliases require the actual name and every face in order. A shared
    # adventure scan has two rules faces but only one image.
    parts = parts or [source]
    faces = card['faces']
    expected = [_NAMES.get((key, face['name']), face['name']) for face in faces]
    images = [source] if source.get('image_uris') else parts
    expected_images = len(faces) if card['splitType'] in ('Transform', 'Modal', 'Meld') else 1
    return (len(images) == expected_images and len(parts) == len(faces)
            and all(p.get('image_uris', {}).get('normal', '').startswith('https://cards.scryfall.io/') for p in images)
            and normal(name) == normal(parts[0].get('name'))
            and all(normal(n) == normal(part.get('name')) for n, part in zip(expected, parts)))
