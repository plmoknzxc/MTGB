"""SA-only adjustments to trigger memory, predicates, target zones and ownership."""
import hashlib

PATCHES = {
    'Forum Filibuster': (
        "c21e64827cc21402ebb57b6f210a7b1722a5819e40c9de8d7d23615782442499",
        "bde6bcb6f02151709f8403d2a08aad8c76bc4be6fda8c3d59fde6f7b42bbd303",
        [
            ('AttachedTo$ Remembered', 'AttachedTo$ DelayTriggerRemembered'),
        ],
    ),
    'Garrulous Sycophant': (
        "ab443411ea55535e2072521ea2aca3606bd3d2139d23df66b91ba9327d87e89f",
        "d5edf976a6dc49ece8c94f44ed9d0866b8faa2250d69570b633a0ae4fc5e7d68",
        [
            ('IsPresent$ Player.You+isMonarch', 'CheckSVar$ X | SVarCompare$ GE1'),
            ('Oracle:', 'SVar:X:Count$Monarch.1.0\nOracle:'),
        ],
    ),
    'Katilda and Lier': (
        "8adee1b875aca32b4c60362adee586026fbb9d17aa459a9a6907666ba25aaa99",
        "a8ff1471d503c06b3a5a5ec4ec108daad581ff3be652eb040febddf25974e68b",
        [
            ('PumpZone$ Graveyard', 'TgtZone$ Graveyard | PumpZone$ Graveyard'),
        ],
    ),
    'Manabond': (
        "f58b34ee2691171501f7d6edf94ee1dc8c52d1e326afb21d19c290e9161d78dd",
        "8464c78041c3547b5235b3ab23f065d65c9eff0521c0e3f602c887456766b1d9",
        [
            ('ChangeType$ Land', 'ChangeType$ Land.YouOwn'),
        ],
    ),
}


def corrected(name, script):
    if name not in PATCHES:
        return script
    before, after, replacements = PATCHES[name]
    if hashlib.sha256(script.encode()).hexdigest() != before:
        raise ValueError("Review updated source for " + name)
    for old, new in replacements:
        script = script.replace(old, new)
    if hashlib.sha256(script.encode()).hexdigest() != after:
        raise ValueError("Review generated script for " + name)
    return script
