"""Local SA runtime corrections, applied after checking each pinned upstream script."""

FIXES = {'Boarded Window': [('SVar:X:Count$TotalDamageReceivedThisTurn', 'SVar:X:PlayerCountPropertyYou$DamageThisTurn')],
 'Culvert Ambusher': [('SVar:TrigBlock:DB$ MustBlock | ValidTgts$ Creature',
                       'SVar:TrigBlock:DB$ Effect | ValidTgts$ Creature | RememberObjects$ Targeted | StaticAbilities$ '
                       'STAurumBlock\n'
                       'SVar:STAurumBlock:Mode$ MustBlock | ValidCreature$ Card.IsRemembered | EffectZone$ Command | '
                       'Description$ Target creature blocks this turn if able.')],
 'Dakra Mystic': [('AB$ Dig | Cost$ U T | Defined$ Player | DigNum$ 1 | Reveal$ True | DestinationZone$ Graveyard | '
                   'Optional$ True | SubAbility$ DBDraw',
                   'AB$ Reveal | Cost$ U T | RevealDefined$ ValidLibrary Card.TopLibrary | SubAbility$ DBDecide'),
                  ('SVar:DBDraw:DB$ Draw | Defined$ Player | NumCards$ 1',
                   'SVar:DBDecide:DB$ GenericChoice | Defined$ You | Choices$ DBPut,DBDraw\n'
                   'SVar:DBPut:DB$ ChangeZone | Defined$ ValidLibrary Card.TopLibrary | Origin$ Library | Destination$ '
                   "Graveyard | SpellDescription$ Put the revealed cards into their owners' graveyards.\n"
                   'SVar:DBDraw:DB$ Draw | Defined$ Player | NumCards$ 1 | SpellDescription$ Each player draws a '
                   'card.')],
 'Elda, Conjurer of Spectacle': [('SVarCompare$ EQ0', 'SVarCompare$ LE1')],
 'Fireglass Mentor': [('RememberMovedToZone$ 1', 'RememberChanged$ True')],
 'Gorbag of Minas Morgul': [['DB$ Sacrifice | Defined$ TriggeredSource',
                             'DB$ SacrificeAll | Defined$ TriggeredSource']],
 'Induce Despair': [('RevealedCards$', 'Revealed$')],
 'Outmuscle': [('DB$ Pump | Defined$ ParentTarget', 'DB$ Pump | Defined$ Targeted.YouCtrl')],
 'Prophetic Titan': [[' | MinCharmNum$ 1', '']],
 'Rise of the Deathbringer': [['RememberDrawn$ AllReplaced', 'RememberDrawn$ True']],
 'Scrap Welder': [('Artifact.YouOwn+cmcLTX', 'Artifact.YouOwn'),
                  ('1/Artifact/artifact with mana value X',
                   '1/Artifact.cmcGTX/artifact with mana value greater than the target'),
                  ('SVar:X:Sacrificed$CardManaCost', 'SVar:X:Targeted$CardManaCost')],
 'Warped Tusker': [('T:Mode$ Cycled | ValidCard$ Card.Self | TriggerZones$ Hand |',
                    'T:Mode$ Cycled | ValidCard$ Card.Self |')]}

def corrected(name, script):
    for before, after in FIXES.get(name, ()):
        if script.count(before) != 1:
            raise ValueError("Recheck SA runtime correction for " + name)
        script = script.replace(before, after)
    return script
