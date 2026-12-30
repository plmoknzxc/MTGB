//! Batch 217. Resolve each activated ability independently, from a legal action.
//! Each entry is a reviewed result after payment. "self" identifies the ability
//! source and "~" marks the opponent's objects. Mana abilities resolve immediately.
//! Extra seats are marked 2: and 3:. Cases with identical outcomes in both games
//! share an expectation. The command entry checks registration. Supplementary
//! two-player scenarios exercise selected triggers and continuous effects.
use super::*;
use mtg_engine::Event;
type Db = mtg_engine::CardDb;
struct Case {
    mana: bool,
    sacrifice: bool,
    index: usize,
    x: u32,
    zone: &'static str,
    seed: &'static [(&'static str, i32)],
    setup: &'static str,
    target: &'static str,
    expected: &'static str,
    four: Option<&'static str>,
}
#[rustfmt::skip]
fn plan(n:&str)->&'static [Case]{match n{
    "Abyssal Harvester"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"death",target:"",expected:"Runeclaw Bear>Exile|token Runeclaw Bear|Runeclaw Bear>Battlefield|Runeclaw Bear=Runeclaw Bear 2/2",four:None}],
    "Aegis of Honor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Aegis of Honor",four:None}],
    "Aetheric Amplifier"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"energy",target:"Runeclaw Bear",expected:"Runeclaw Bear P1P1+2|Runeclaw Bear=Runeclaw Bear 6/6",four:None}],
    "Agent's Toolkit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Ajani Steadfast"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 2/2 [FirstStrike,Vigilance,Lifelink]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 3/3 [FirstStrike,Vigilance,Lifelink]|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3|Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|Rumbling Baloth=Rumbling Baloth 5/5",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Ajani Steadfast",four:None}],
    "Ajani Unyielding"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal3|Wind Drake>Hand|Forest>Library|Shock>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Exile|life1+1",four:Some("3:Runeclaw Bear>Exile|life3+2")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+5|Universal Automaton P1P1+5|Memnite P1P1+5|Rumbling Baloth P1P1+5|Runeclaw Bear=Runeclaw Bear 7/7|Universal Automaton=Universal Automaton 6/6 [Changeling]|Memnite=Memnite 6/6|Rumbling Baloth=Rumbling Baloth 9/9",four:None}],
    "Ajani, Sleeper Agent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Forest>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth P1P1+1|~Wind Drake P1P1+1|~Memnite P1P1+1|~Rumbling Baloth=Rumbling Baloth 5/5 [Vigilance]|~Wind Drake=Wind Drake 3/3 [Flying,Vigilance]|~Memnite=Memnite 2/2 [Vigilance]|continuous+1",four:Some("~Memnite P1P1+1|2:Runeclaw Bear P1P1+1|3:Runeclaw Bear P1P1+1|~Memnite=Memnite 2/2 [Vigilance]|2:Runeclaw Bear=Runeclaw Bear 3/3 [Vigilance]|3:Runeclaw Bear=Runeclaw Bear 3/3 [Vigilance]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Ajani, Sleeper Agent Emblem",four:None}],
    "Akim, the Soaring Wind"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"populate",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [DoubleStrike]|continuous+1",four:None}],
    "Akiri, Fearless Voyager"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attached",target:"",expected:"tap Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 2/2 [Indestructible]|continuous+1",four:None}],
    "Aladdin's Lamp"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Aladdin's Lamp",four:None}],
    "Alaundo the Seer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Exile|Walking Corpse TIME+2|continuous+1",four:None}],
    "Allosaurus Shepherd"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 5/5 [Changeling]|self=Allosaurus Shepherd 5/5|continuous+1",four:None}],
    "Aminatou, the Fateshifter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes>Exile|Wastes>Battlefield|Wastes=Wastes",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear controller1|Universal Automaton controller1|Memnite controller1|Rumbling Baloth controller1|Bone Saw controller1|~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|~Bone Saw controller0|~Exploration controller0",four:Some("Runeclaw Bear controller1|Universal Automaton controller1|Memnite controller1|Rumbling Baloth controller1|Bone Saw controller1|~Rumbling Baloth controller2|~Wind Drake controller2|~Memnite controller2|~Bone Saw controller2|~Exploration controller2|2:Runeclaw Bear controller3|3:Runeclaw Bear controller0")}],
    "Angel of Grace"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"life0-30",four:None}],
    "Angrath, the Flame-Chained"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Graveyard|life1-2",four:Some("~Shock>Graveyard|2:Island>Graveyard|3:Island>Graveyard|life1-2|life2-2|life3-2")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite controller0|~Memnite=Memnite 1/1 [Haste]|delayed+1|continuous+1",four:Some("3:Runeclaw Bear controller0|3:Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|delayed+1|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2",four:Some("life1-2|life2-1|life3-1")}],
    "Apple of Eden, Isu Relic"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile|~Island>Exile|~Wind Drake>Exile|~Memnite>Exile|command Apple of Eden, Isu Relic|delayed+1",four:Some("3:Island>Exile|3:Forest>Exile|command Apple of Eden, Isu Relic|delayed+1")}],
    "Arcane Artisan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Hand|~Shock>Exile",four:Some("3:Forest>Hand|3:Island>Exile")}],
    "Archway of Innovation"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Archway of Innovation",four:None}],
    "Arcum's Whistle"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Forest|tap Island|tap Plains|tap Forest",four:None}],
    "Arek, False Goldwarden"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"enter",target:"",expected:"life1-4|life0+4",four:Some("life3-4|life0+4")}],
    "Armageddon Clock"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("DOOM",5)],setup:"upkeep",target:"",expected:"self DOOM-1",four:None}],
    "Arwen, Mortal Queen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("INDESTRUCTIBLE",3)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite LIFELINK+1|self P1P1+1|self LIFELINK+1|self=Arwen, Mortal Queen 3/3 [EtbCounter(INDESTRUCTIBLE, Fixed(1)),Indestructible,Lifelink]|~Memnite=Memnite 2/2 [Lifelink,Indestructible]|continuous+1",four:Some("3:Runeclaw Bear P1P1+1|3:Runeclaw Bear LIFELINK+1|self P1P1+1|self LIFELINK+1|self=Arwen, Mortal Queen 3/3 [EtbCounter(INDESTRUCTIBLE, Fixed(1)),Indestructible,Lifelink]|3:Runeclaw Bear=Runeclaw Bear 3/3 [Lifelink,Indestructible]|continuous+1")}],
    "Ascendant Spirit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Warrior|self=Ascendant Spirit 2/3|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self FLYING+1|self=Ascendant Spirit 4/4 [Flying]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self P1P1+2|self=Ascendant Spirit 6/6 [Flying]|continuous+1",four:None}],
    "Ashiok, Nightmare Weaver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Exile|~Wind Drake>Exile|~Shock>Exile",four:Some("3:Forest>Exile|3:Wind Drake>Exile|3:Shock>Exile")},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Exile|~Island>Exile|~Wind Drake>Exile|~Memnite>Exile|~Runeclaw Bear>Exile|~Shock>Exile",four:Some("~Shock>Exile|~Island>Exile|~Wind Drake>Exile|~Memnite>Exile|2:Island>Exile|2:Forest>Exile|3:Island>Exile|3:Forest>Exile|~Runeclaw Bear>Exile|~Shock>Exile|2:Memnite>Exile|3:Memnite>Exile")}],
    "Atomwheel Acrobats"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 2|self P1P1+2|self=Atomwheel Acrobats 5/4",four:None}],
    "Audacious Knuckleblade"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"twin",target:"",expected:"Audacious Knuckleblade>Hand|Audacious Knuckleblade>Battlefield|entered tapped Audacious Knuckleblade|Audacious Knuckleblade=Audacious Knuckleblade 4/4",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"twin",target:"",expected:"Audacious Knuckleblade>Graveyard|Forest>Graveyard|surveil 2/2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"twin",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|self=Audacious Knuckleblade 4/4 [Haste]|continuous+1",four:None}],
    "Autumn Willow"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Autumn Willow",four:None}],
    "Avacyn, Guardian Angel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Avacyn, Guardian Angel",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Avacyn, Guardian Angel",four:None}],
    "Ayli, Eternal Pilgrim"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0+4",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Exploration>Exile",four:Some("3:Runeclaw Bear>Exile")}],
    "Azlask, the Swelling Scourge"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 1/1 [Changeling,Indestructible,Annihilator(1)]|continuous+1",four:None}],
    "Azula, Ruthless Firebender"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Azula, Ruthless Firebender 3/3 [Firebending(Fixed(1)),Menace]|continuous+1",four:None}],
    "Baba Lysaga, Night Witch"=> &[Case { sacrifice:true,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-3|life0+3|Forest>Hand|Wind Drake>Hand|Shock>Hand",four:Some("life1-3|life2-3|life3-3|life0+3|Forest>Hand|Wind Drake>Hand|Shock>Hand")}],
    "Bag of Devouring"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Bone Saw>Exile|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"roll 6|Walking Corpse>Hand",four:None}],
    "Balduvian Shaman"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"whiteEnch",target:"",expected:"Glorious Anthem=Glorious Anthem [CumulativeUpkeep]|continuous+1",four:None}],
    "Balduvian Warlord"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"blocks",target:"",expected:"blocked|chose Runeclaw Bear|blocks Some([(\"~Rumbling Baloth\", \"Runeclaw Bear, (\"~Memnite\", \"Runeclaw Bear])",four:None}],
    "Baloth Prime"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Beast Token|Beast Token>Battlefield|life0+2|entered tapped Beast Token|Beast Token=Beast Token 4/4",four:None}],
    "Bamboozling Beeble"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Bamboozling Beeble",four:None}],
    "Barbed Wire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Barbed Wire",four:None}],
    "Baron Helmut Zemo"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"baron",target:"",expected:"Phyrexian Obliterator>Battlefield|Phyrexian Obliterator>Battlefield|Phyrexian Obliterator>Battlefield|Phyrexian Obliterator=Phyrexian Obliterator 5/5 [Trample]|Phyrexian Obliterator=Phyrexian Obliterator 5/5 [Trample]|Phyrexian Obliterator=Phyrexian Obliterator 5/5 [Trample]",four:None}],
    "Basri Ket"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite=Memnite 2/2 [Indestructible]|continuous+1",four:Some("3:Runeclaw Bear P1P1+1|3:Runeclaw Bear=Runeclaw Bear 3/3 [Indestructible]|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Basri Ket",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Basri Ket",four:None}],
    "Bazaar Trader"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"B",expected:"self controller1",four:None}],
    "Beacon of Destiny"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Beacon of Destiny",four:None}],
    "Benevolent Hydra"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",3)],setup:"",target:"",expected:"Rumbling Baloth P1P1+2|Rumbling Baloth=Rumbling Baloth 6/6",four:None}],
    "Bilbo, Birthday Celebrant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"bilbo",target:"",expected:"Memnite>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Wind Drake>Battlefield|Memnite=Memnite 1/1|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Wind Drake=Wind Drake 2/2 [Flying]",four:None}],
    "Bill the Pony"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"food",target:"",expected:"command Bill the Pony",four:None}],
    "Bison Whistle"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard",four:None}],
    "Bitter Work"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Wastes P1P1+4|Wastes +creature|Wastes=Wastes 4/4 [Haste]|continuous+1",four:None}],
    "Black Panther, Wakandan King"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"landCounter",target:"Forest",expected:"Forest P1P1-2|~Memnite P1P1+2|life0+2|Forest>Hand|~Memnite=Memnite 5/5",four:Some("Forest P1P1-2|3:Runeclaw Bear P1P1+2|life0+2|Forest>Hand|3:Runeclaw Bear=Runeclaw Bear 6/6")}],
    "Bloated Processor"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|self=Bloated Processor 4/3",four:None}],
    "Bomb Squad"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite FUSE+1",four:Some("3:Runeclaw Bear FUSE+1")}],
    "Bone Shaman"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Bone Shaman",four:None}],
    "Bronzehide Lion"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Bronzehide Lion 3/3 [Indestructible]|continuous+1",four:None}],
    "Bucolic Ranch"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Library",four:None}],
    "Buried Treasure"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self>Graveyard|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand",four:None}],
    "Calim, Djinn Emperor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"tap ~Exploration|Forest>Hand",four:Some("tap 3:Runeclaw Bear|Forest>Hand")}],
    "Calix, Destiny's Hand"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"enchantTop",target:"",expected:"reveal1|Exploration>Hand|Shock>Library|Forest>Library|Wind Drake>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"enchantment",target:"",expected:"~Exploration>Exile|command Calix, Destiny's Hand",four:Some("3:Runeclaw Bear>Exile|command Calix, Destiny's Hand")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"graveEnch",target:"",expected:"Exploration>Battlefield|Exploration=Exploration",four:None}],
    "Camellia, the Seedmiser"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling,Menace]",four:None}],
    "Capricopian"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"goat",target:"",expected:"self P1P1+1|self=Capricopian 6/6 [EtbCounter(P1P1, X)]",four:None}],
    "Captain Jean-Luc Picard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ship",target:"",expected:"Rescue Skiff CHARGE+7|Rescue Skiff>Battlefield|Walking Corpse>Battlefield|Rescue Skiff=Rescue Skiff 5/6|Walking Corpse=Walking Corpse 3/3",four:None}],
    "Cayth, Famed Mechanist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"populate",target:"",expected:"Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 3/3 [Changeling]",four:None}],
    "Chandra Ablaze"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|~Shock>Graveyard|~Island>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand|~Forest>Hand|~Wind Drake>Hand|~Shock>Hand",four:Some("Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|~Shock>Graveyard|~Island>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|2:Island>Graveyard|2:Forest>Graveyard|3:Island>Graveyard|3:Forest>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand|~Forest>Hand|~Wind Drake>Hand|~Shock>Hand|2:Forest>Hand|2:Wind Drake>Hand|2:Shock>Hand|3:Forest>Hand|3:Wind Drake>Hand|3:Shock>Hand")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0-2|Shock>Graveyard",four:None}],
    "Chandra's Regulator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Chandra, Acolyte of Flame"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Elemental Token|Elemental Token>Battlefield|token Elemental Token|Elemental Token>Battlefield|Elemental Token=Elemental Token 1/1 [Haste]|Elemental Token=Elemental Token 1/1 [Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap Mountain|life0-2|Shock>Exile",four:None}],
    "Chandra, Awakened Inferno"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command ~Emblem — Chandra, Awakened Inferno",four:Some("command ~Emblem — Chandra, Awakened Inferno|command 2:Emblem — Chandra, Awakened Inferno|command 3:Emblem — Chandra, Awakened Inferno")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear dmg3|Memnite dmg3|Rumbling Baloth dmg3|~Rumbling Baloth dmg3|~Wind Drake dmg3|~Memnite dmg3|Runeclaw Bear>Graveyard|Memnite>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear dmg3|Memnite dmg3|Rumbling Baloth dmg3|~Rumbling Baloth dmg3|~Wind Drake dmg3|~Memnite dmg3|2:Runeclaw Bear dmg3|3:Runeclaw Bear dmg3|Runeclaw Bear>Graveyard|Memnite>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Exile",four:Some("3:Runeclaw Bear dmg2|3:Runeclaw Bear>Exile")}],
    "Chandra, Bold Pyromancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2|pool [0, 0, 0, 2, 0, 0]",four:Some("life3-2|pool [0, 0, 0, 2, 0, 0]")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg3|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-10|~Rumbling Baloth dmg10|~Wind Drake dmg10|~Memnite dmg10|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("life3-10|3:Runeclaw Bear dmg10|3:Runeclaw Bear>Graveyard")}],
    "Chandra, Chill of Compliance"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|surveil 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Bone Saw|~Bone Saw STUN+2",four:Some("tap 3:Runeclaw Bear|3:Runeclaw Bear STUN+2")},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Chandra, Chill of Compliance",four:None}],
    "Chandra, Dressed to Kill"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-1|self dmg1|pool [0, 0, 0, 1, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|command Chandra, Dressed to Kill",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|command Chandra, Dressed to Kill|command Emblem — Chandra, Dressed to Kill",four:None}],
    "Chandra, Fire Artisan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|command Chandra, Fire Artisan",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-7|Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile|command Chandra, Fire Artisan",four:None}],
    "Chandra, Flame's Catalyst"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-3",four:Some("life1-3|life2-3|life3-3")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap Mountain|life0-2|Shock>Exile",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand|command Chandra, Flame's Catalyst",four:None}],
    "Chandra, Flame's Fury"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|life1-2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|life3-2|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-10|~Rumbling Baloth dmg10|~Wind Drake dmg10|~Memnite dmg10|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("life3-10|3:Runeclaw Bear dmg10|3:Runeclaw Bear>Graveyard")}],
    "Chandra, Heart of Fire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Forest>Exile|Wind Drake>Exile|Shock>Exile|command Chandra, Heart of Fire",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal5|Shock>Exile|Shock>Exile|Shock>Exile|Shock>Exile|Shock>Exile|command Chandra, Heart of Fire|pool [0, 0, 0, 6, 0, 0]",four:None}],
    "Chandra, Legacy of Fire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 1, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-1|Forest>Exile|command Chandra, Legacy of Fire",four:None}],
    "Chandra, Pyromaster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-1|self dmg1|Rumbling Baloth dmg1|Rumbling Baloth=Rumbling Baloth 4/4 [CantBlock]|self=Chandra, Pyromaster [CantBlock]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|command Chandra, Pyromaster",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|life0-2|Shock>Graveyard|life0-2|Shock>Graveyard|life0-2|Shock>Graveyard",four:None}],
    "Chandra, Spark Hunter"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton>Graveyard|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Vehicle Token|Vehicle Token>Battlefield|Vehicle Token=Vehicle Token 3/2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Chandra, Spark Hunter",four:None}],
    "Chandra, Torch of Defiance"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|life1-2",four:Some("Forest>Exile|life1-2|life2-2|life3-2")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 2, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Chandra, Torch of Defiance",four:None}],
    "Chandra, the Firebrand"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"delayed+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0-6|life1-6|Runeclaw Bear dmg6|Universal Automaton dmg6|Memnite dmg6|~Memnite dmg6|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Memnite>Graveyard",four:Some("life0-6|life1-6|life2-6|life3-6|Runeclaw Bear dmg6|3:Runeclaw Bear dmg6|Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Chaos Harlequin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|self=Chaos Harlequin -2/4|continuous+1",four:None}],
    "Chatterfang, Squirrel General"=> &[Case { sacrifice:true,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1",four:Some("3:Runeclaw Bear>Graveyard|continuous+1")}],
    "Chicken à la King"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|Universal Automaton P1P1+1|self P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Chicken à la King 3/3",four:None}],
    "Chief Montgomery Scott"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse P1P1+6|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 8/8",four:None}],
    "Chitinous Crawler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"grave",target:"",expected:"tap Mountain|tap Wastes|tap Wastes|tap Wastes|Hill Giant>Battlefield|Hill Giant=Hill Giant 3/3",four:None}],
    "Chronicler of Worship"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Clockwork Avian"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self P1P0+2|self=Clockwork Avian 2/4 [Flying,EtbCounter(P1P0, Fixed(4))]",four:None}],
    "Clockwork Beast"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self P1P0+2|self=Clockwork Beast 2/4 [EtbCounter(P1P0, Fixed(7))]",four:None}],
    "Clockwork Steed"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self P1P0+2|self=Clockwork Steed 2/3 [EtbCounter(P1P0, Fixed(4))]",four:None}],
    "Clockwork Swarm"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self P1P0+2|self=Clockwork Swarm 2/3 [EtbCounter(P1P0, Fixed(4))]",four:None}],
    "Codie, Ravenous Codex"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"prep",target:"",expected:"Student prepared true",four:None}],
    "Coffin Queen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Runeclaw Bear>Battlefield|~Runeclaw Bear=Runeclaw Bear 2/2|delayed+2",four:Some("3:Memnite>Battlefield|3:Memnite=Memnite 1/1|delayed+2")}],
    "Combine Guildmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Combine Guildmage",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Rumbling Baloth P1P1-1|self P1P1+1|Rumbling Baloth=Rumbling Baloth 6/6|self=Combine Guildmage 3/3",four:None}],
    "Comet, Stellar Pup"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"roll 2|self LOYALTY+2|token Squirrel Token|Squirrel Token>Battlefield|token Squirrel Token|Squirrel Token>Battlefield|Squirrel Token=Squirrel Token 1/1 [Haste]|Squirrel Token=Squirrel Token 1/1 [Haste]|continuous+1",four:None}],
    "Component Pouch"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("COMPONENT",3)],setup:"",target:"",expected:"tap self|self COMPONENT-1|pool [1, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 16|self COMPONENT+2",four:None}],
    "Conduit of Worlds"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1|command Conduit of Worlds",four:None}],
    "Costume Closet"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",5)],setup:"",target:"",expected:"self P1P1-1|Rumbling Baloth P1P1+1|Rumbling Baloth=Rumbling Baloth 5/5",four:None}],
    "Cover of Winter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snow",target:"",expected:"self AGE+1",four:None}],
    "Coveted Jewel"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 3, 0]",four:None}],
    "Crooked Scales"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"coin false|tap Island|tap Plains|tap Forest|coin true|~Memnite>Graveyard",four:Some("coin false|tap Island|tap Plains|tap Forest|coin true|3:Runeclaw Bear>Graveyard")}],
    "Cryptex"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("UNLOCK",5)],setup:"",target:"",expected:"tap self|Walking Corpse>Exile|Shock>Exile|Island>Exile|self UNLOCK+1|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("UNLOCK",5)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|surveil 3/3|Memnite>Hand|Plains>Hand|Island>Hand",four:None}],
    "Curie, Emergent Intelligence"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Memnite 1/1",four:None}],
    "Cyclopean Tomb"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"~Forest MIRE+1|command Cyclopean Tomb",four:Some("3:Island MIRE+1|command Cyclopean Tomb")}],
    "Dack Fayden"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Hand|~Wind Drake>Hand|~Shock>Graveyard|~Island>Graveyard",four:Some("3:Forest>Hand|3:Wind Drake>Hand|3:Island>Graveyard|3:Forest>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Bone Saw controller0",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Dack Fayden",four:None}],
    "Dakkon, Shadow Slayer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|surveil 2/2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Exile",four:Some("3:Runeclaw Bear>Exile")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1",four:None}],
    "Dalkovan Encampment"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Dalkovan Encampment",four:None}],
    "Daretti, Ingenious Iconoclast"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Construct Token|Construct Token>Battlefield|Construct Token=Construct Token 1/1 [Defender]",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton>Graveyard|~Bone Saw>Graveyard",four:Some("Universal Automaton>Graveyard|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Bone Saw|Bone Saw>Battlefield|token Bone Saw|Bone Saw>Battlefield|token Bone Saw|Bone Saw>Battlefield|Bone Saw=Bone Saw [Equip]|Bone Saw=Bone Saw [Equip]|Bone Saw=Bone Saw [Equip]",four:None}],
    "Daretti, Scrap Savant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Forest>Hand|Wind Drake>Hand",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton>Graveyard|Memnite>Battlefield|Memnite=Memnite 1/1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Daretti, Scrap Savant",four:None}],
    "Daughter of Autumn"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"whiteC",target:"",expected:"command Daughter of Autumn",four:None}],
    "Davriel, Soul Broker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Davriel, Soul Broker",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|life0-6",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1",four:Some("3:Runeclaw Bear>Graveyard|continuous+1")}],
    "Deadpool, Trading Card"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Hand",four:Some("~Forest>Hand|2:Forest>Hand|3:Forest>Hand")}],
    "Decimator Web"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-2|player1 POISON+1|~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|~Plains>Graveyard|~Island>Graveyard",four:Some("life3-2|player3 POISON+1|3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|3:Memnite>Graveyard|3:Plains>Graveyard|3:Island>Graveyard")}],
    "Deep Water"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Deep Water",four:None}],
    "Delif's Cone"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Delif's Cone",four:None}],
    "Delif's Cube"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Delif's Cube",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("CUBE",3)],setup:"",target:"",expected:"regen ~Memnite",four:Some("regen 3:Runeclaw Bear")}],
    "Demonic Hordes"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard",four:Some("3:Island>Graveyard")}],
    "Desert Cenote"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"chosen",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"chosen",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]",four:None}],
    "Detection Tower"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Detection Tower",four:None}],
    "Diamond City"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("SHIELD",5)],setup:"enter",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("SHIELD",5)],setup:"enter",target:"",expected:"self SHIELD-1|Memnite SHIELD+1",four:None}],
    "Digsite Conservator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Wastes|tap Wastes|tap Wastes|tap Forest|Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand|Bone Saw>Exile|Forest>Exile|Hill Giant>Exile|Memnite>Exile",four:Some("tap Wastes|tap Wastes|tap Wastes|tap Forest|Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand|Walking Corpse>Exile|Shock>Exile|Hill Giant>Exile|Memnite>Exile")}],
    "Dihada, Binder of Wills"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"whiteC",target:"",expected:"Isamaru, Hound of Konda=Isamaru, Hound of Konda 2/2 [Vigilance,Lifelink,Indestructible]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"whiteC",target:"",expected:"reveal4|Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Memnite>Graveyard|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"whiteC",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|~Bone Saw controller0|~Exploration controller0|Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Bone Saw=Bone Saw [Equip,Haste]|self=Dihada, Binder of Wills [Haste]|Isamaru, Hound of Konda=Isamaru, Hound of Konda 2/2 [Haste]|~Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Wind Drake=Wind Drake 2/2 [Flying,Haste]|~Memnite=Memnite 1/1 [Haste]|~Bone Saw=Bone Saw [Equip,Haste]|~Exploration=Exploration [Haste]|continuous+1",four:Some("~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|~Bone Saw controller0|~Exploration controller0|2:Runeclaw Bear controller0|3:Runeclaw Bear controller0|Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Bone Saw=Bone Saw [Equip,Haste]|self=Dihada, Binder of Wills [Haste]|Isamaru, Hound of Konda=Isamaru, Hound of Konda 2/2 [Haste]|~Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Wind Drake=Wind Drake 2/2 [Flying,Haste]|~Memnite=Memnite 1/1 [Haste]|~Bone Saw=Bone Saw [Equip,Haste]|~Exploration=Exploration [Haste]|2:Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|3:Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|continuous+1")}],
    "Dino DNA"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Runeclaw Bear>Exile",four:Some("3:Memnite>Exile")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"token Walking Corpse|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 6/6 [Trample]",four:None}],
    "Djinn of Infinite Deceits"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear controller1|~Memnite controller0",four:Some("Runeclaw Bear controller3|3:Runeclaw Bear controller0")}],
    "Doc Samson, Super Psychiatrist"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 3, 0]",four:None}],
    "Dollhouse of Horrors"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Hill Giant|Hill Giant>Battlefield|Hill Giant=Hill Giant 3/3 [Haste]|continuous+1",four:None}],
    "Domri Rade"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"creatureTop",target:"",expected:"reveal1|Runeclaw Bear>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|Rumbling Baloth dmg1|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|Rumbling Baloth dmg2|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [DoubleStrike,Trample,Hexproof,Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,DoubleStrike,Trample,Hexproof,Haste]|Memnite=Memnite 1/1 [DoubleStrike,Trample,Hexproof,Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [DoubleStrike,Trample,Hexproof,Haste]|command Emblem — Domri Rade",four:None}],
    "Domri, Anarch of Bolas"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Domri, Anarch of Bolas|pool [0, 0, 0, 1, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg5|Rumbling Baloth dmg1|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg5|Rumbling Baloth dmg2|3:Runeclaw Bear>Graveyard")}],
    "Domri, City Smasher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/3 [Haste]|Universal Automaton=Universal Automaton 2/2 [Changeling,Haste]|Memnite=Memnite 2/2 [Haste]|Rumbling Baloth=Rumbling Baloth 5/5 [Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg3|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+3|Universal Automaton P1P1+3|Memnite P1P1+3|Rumbling Baloth P1P1+3|Runeclaw Bear=Runeclaw Bear 5/5 [Trample]|Universal Automaton=Universal Automaton 4/4 [Changeling,Trample]|Memnite=Memnite 4/4 [Trample]|Rumbling Baloth=Rumbling Baloth 7/7 [Trample]|continuous+1",four:None}],
    "Donatello, Mutant Mechanic"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Bone Saw P1P1+3|Bone Saw +creature|Bone Saw=Bone Saw 3/3 [Equip]|continuous+1",four:None}],
    "Dora Milaje Elite"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"whiteC",target:"",expected:"Isamaru, Hound of Konda=Isamaru, Hound of Konda 2/2 [Indestructible]|continuous+1",four:None}],
    "Dovin Baan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite -2/1|command Dovin Baan",four:Some("3:Runeclaw Bear=Runeclaw Bear -1/2|command Dovin Baan")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+2|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Dovin Baan",four:None}],
    "Dovin, Architect of Law"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+2|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Memnite|~Memnite=Memnite 1/1 [SkipNextUntap]|continuous+1",four:Some("tap 3:Runeclaw Bear|3:Runeclaw Bear=Runeclaw Bear 2/2 [SkipNextUntap]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Rumbling Baloth|tap ~Wind Drake|tap ~Memnite|tap ~Bone Saw|tap ~Exploration|tap ~Island|tap ~Plains|tap ~Forest",four:Some("tap 3:Island|tap 3:Runeclaw Bear")}],
    "Dovin, Grand Arbiter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Dovin, Grand Arbiter",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Thopter Token|Thopter Token>Battlefield|life0+1|Thopter Token=Thopter Token 1/1 [Flying]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Library|Forest>Library|Plains>Library|Shock>Library|Wind Drake>Library|Memnite>Library|Island>Library",four:None}],
    "Dovin, Hand of Control"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Dovin, Hand of Control",four:None}],
    "Drix Interlacer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"enter",target:"",expected:"Forest>Hand|Wind Drake>Hand",four:None}],
    "ED-E, Lonesome Eyebot"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Ebon Praetor"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self M2M2-1|self=Ebon Praetor 5/5 [FirstStrike,Trample]",four:None}],
    "Edifice of Authority"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self BRICK+1|~Memnite=Memnite 1/1 [CantAttackKw]|continuous+1",four:Some("self BRICK+1|3:Runeclaw Bear=Runeclaw Bear 2/2 [CantAttackKw]|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("BRICK",3)],setup:"",target:"",expected:"command Edifice of Authority",four:None}],
    "Ellywick Tumblestrum"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Wind Drake>Hand|Memnite>Library|Plains>Library|Shock>Library|Island>Library|Forest>Library",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Trample,Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Trample,Haste]|Memnite=Memnite 1/1 [Trample,Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Trample,Haste]|command Ellywick Tumblestrum",four:None}],
    "Elminster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|scry 2/2|command Elminster",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"creatureTop",target:"",expected:"Runeclaw Bear>Exile|token Faerie Dragon Token|Faerie Dragon Token>Battlefield|token Faerie Dragon Token|Faerie Dragon Token>Battlefield|Faerie Dragon Token=Faerie Dragon Token 1/1 [Flying]|Faerie Dragon Token=Faerie Dragon Token 1/1 [Flying]",four:None}],
    "Elrond, Moon-Reader"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Rumbling Baloth>Exile|Bone Saw>Exile|delayed+1",four:None}],
    "Elspeth Resplendent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite FLYING+1|~Memnite=Memnite 2/2 [Flying]",four:Some("3:Runeclaw Bear P1P1+1|3:Runeclaw Bear FLYING+1|3:Runeclaw Bear=Runeclaw Bear 3/3 [Flying]")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Forest SHIELD+1|Forest>Battlefield|Island>Library|Memnite>Library|Forest>Library|Plains>Library|Wind Drake>Library|Shock>Library|Forest=Forest",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Angel Token|Angel Token>Battlefield|token Angel Token|Angel Token>Battlefield|token Angel Token|Angel Token>Battlefield|token Angel Token|Angel Token>Battlefield|token Angel Token|Angel Token>Battlefield|Angel Token=Angel Token 3/3 [Flying]|Angel Token=Angel Token 3/3 [Flying]|Angel Token=Angel Token 3/3 [Flying]|Angel Token=Angel Token 3/3 [Flying]|Angel Token=Angel Token 3/3 [Flying]",four:None}],
    "Elspeth, Knight-Errant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Soldier Token|Soldier Token>Battlefield|Soldier Token=Soldier Token 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 4/4 [Flying]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 5/5 [Flying]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Indestructible]|Universal Automaton=Universal Automaton 1/1 [Changeling,Indestructible]|Memnite=Memnite 1/1 [Indestructible]|Rumbling Baloth=Rumbling Baloth 4/4 [Indestructible]|Bone Saw=Bone Saw [Equip,Indestructible]|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|command Emblem — Elspeth, Knight-Errant",four:None}],
    "Elspeth, Storm Slayer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Soldier Token|Soldier Token>Battlefield|token Soldier Token|Soldier Token>Battlefield|Soldier Token=Soldier Token 1/1|Soldier Token=Soldier Token 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3 [Flying]|Universal Automaton=Universal Automaton 2/2 [Changeling,Flying]|Memnite=Memnite 2/2 [Flying]|Rumbling Baloth=Rumbling Baloth 5/5 [Flying]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake>Graveyard",four:None}],
    "Elspeth, Sun's Champion"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Soldier Token|Soldier Token>Battlefield|token Soldier Token|Soldier Token>Battlefield|token Soldier Token|Soldier Token>Battlefield|Soldier Token=Soldier Token 1/1|Soldier Token=Soldier Token 1/1|Soldier Token=Soldier Token 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth>Graveyard|~Rumbling Baloth>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4 [Flying]|Universal Automaton=Universal Automaton 3/3 [Changeling,Flying]|Memnite=Memnite 3/3 [Flying]|Rumbling Baloth=Rumbling Baloth 6/6 [Flying]|command Emblem — Elspeth, Sun's Champion",four:None}],
    "Elvish Refueler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|self=Elvish Refueler 3/4",four:None}],
    "Emrakul, the Exigent Doom"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"command Emrakul, the Exigent Doom",four:None}],
    "Energy Vortex"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self VORTEX+2",four:None}],
    "Enhanced Surveillance"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Library|Shock>Library|Island>Library|Bone Saw>Library|Forest>Library|Hill Giant>Library|Memnite>Library",four:None}],
    "Ertai's Familiar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Ertai's Familiar",four:None}],
    "Esoteric Duplicator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Wastes|tap Forest|Forest>Hand|delayed+1",four:None}],
    "Evolved Sleeper"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Evolved Sleeper 2/2|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self DEATHTOUCH+1|self +Phyrexian|self=Evolved Sleeper 3/3 [Deathtouch]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self P1P1+1|Forest>Hand|life0-1|self=Evolved Sleeper 4/4 [Deathtouch]",four:None}],
    "Expert-Level Safe"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self>Graveyard",four:None}],
    "Explorer's Cache"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",5)],setup:"",target:"",expected:"self P1P1-1|~Memnite P1P1+1|~Memnite=Memnite 2/2",four:Some("self P1P1-1|3:Runeclaw Bear P1P1+1|3:Runeclaw Bear=Runeclaw Bear 3/3")}],
    "Eyes Everywhere"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self controller1|~Exploration controller0",four:Some("self controller3|3:Runeclaw Bear controller0")}],
    "Fifty Feet of Rope"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 1/1 [Changeling,CantBlock]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [SkipNextUntap]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 2/2 [SkipNextUntap]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 1/1",four:None}],
    "Figure of Destiny"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Figure of Destiny 2/2|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Warrior|self=Figure of Destiny 4/4|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Avatar|self=Figure of Destiny 8/8 [Flying,FirstStrike]|continuous+1",four:None}],
    "Figure of Fable"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Scout|self=Figure of Fable 2/3|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Figure of Fable 4/5|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Avatar|self=Figure of Fable 7/8 [ProtectionFrom]|continuous+1",four:None}],
    "Fires of Mount Doom"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|command Fires of Mount Doom",four:None}],
    "Flickerform"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"Runeclaw Bear>Exile|self>Graveyard|delayed+1",four:None}],
    "Folio of Fancies"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|~Forest>Hand|~Wind Drake>Hand",four:Some("Forest>Hand|Wind Drake>Hand|~Forest>Hand|~Wind Drake>Hand|2:Forest>Hand|2:Wind Drake>Hand|3:Forest>Hand|3:Wind Drake>Hand")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard",four:Some("~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|2:Forest>Graveyard|2:Wind Drake>Graveyard|3:Forest>Graveyard|3:Wind Drake>Graveyard")}],
    "Font of Agonies"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("BLOOD",5)],setup:"",target:"",expected:"~Memnite>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")}],
    "Forger's Foundry"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"life0-2|Shock>Graveyard",four:None}],
    "Forsaken Crossroads"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"chosen",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]",four:None}],
    "Freyalise, Skyshroud Partisan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 2/2 [Changeling]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"elf",target:"",expected:"Nissa's Chosen>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"Regal Force>Battlefield|conjured Regal Force|Forest>Hand|Wind Drake>Hand|Shock>Hand|Regal Force=Regal Force 5/5",four:None}],
    "Frodo, Sauron's Bane"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Scout|self=Frodo, Sauron's Bane 2/3 [Lifelink]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Rogue|continuous+1",four:None}],
    "Fuel Tank Feaster"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Furgul, Quag Nurturer"=> &[Case { sacrifice:true,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|Runeclaw Bear>Graveyard|pool [0, 0, 0, 0, 2, 0]",four:None}],
    "Gargantuan Gorilla"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg7|self dmg1|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg7|self dmg2|3:Runeclaw Bear>Graveyard")}],
    "Garruk, Savage Herald"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"creatureTop",target:"",expected:"reveal1|Runeclaw Bear>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"continuous+1",four:None}],
    "Gatewatch Beacon"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]",four:None}],
    "Gauntlets of Chaos"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear controller1|~Memnite controller0",four:Some("Runeclaw Bear controller3|3:Runeclaw Bear controller0")}],
    "Gem of Becoming"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Island>Hand",four:None}],
    "General Jarkeld"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"blocks",target:"",expected:"blocks Some([(\"~Rumbling Baloth\", \"Universal Automaton, (\"~Memnite\", \"Runeclaw Bear])",four:None}],
    "General's Regalia"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command General's Regalia",four:None}],
    "Gerrard's Hourglass Pendant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"death",target:"",expected:"Runeclaw Bear>Battlefield|entered tapped Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 2/2",four:None}],
    "Geyadrone Dihada"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2|life0+2|~Memnite CORRUPTION+1",four:Some("life1-2|life2-2|life3-2|life0+2|3:Runeclaw Bear CORRUPTION+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite controller0|~Memnite CORRUPTION+1|~Memnite=Memnite 1/1 [Haste]|continuous+1",four:Some("3:Runeclaw Bear controller0|3:Runeclaw Bear CORRUPTION+1|3:Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"corrupt",target:"",expected:"~Rumbling Baloth controller0",four:None}],
    "Giant Oyster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapfoe",target:"",expected:"command Giant Oyster",four:None}],
    "Gideon of the Trials"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Gideon of the Trials",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +creature|self=Gideon of the Trials 4/4 [Indestructible]|command Gideon of the Trials|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Gideon of the Trials",four:None}],
    "Gideon, Martial Paragon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/3|Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|Rumbling Baloth=Rumbling Baloth 5/5|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +creature|self=Gideon, Martial Paragon 5/5 [Indestructible]|command Gideon, Martial Paragon|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Rumbling Baloth|tap ~Wind Drake|tap ~Memnite|Runeclaw Bear=Runeclaw Bear 4/4|Universal Automaton=Universal Automaton 3/3 [Changeling]|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6|continuous+1",four:Some("tap ~Rumbling Baloth|tap ~Wind Drake|tap ~Memnite|tap 2:Runeclaw Bear|tap 3:Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 4/4|Universal Automaton=Universal Automaton 3/3 [Changeling]|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6|continuous+1")}],
    "Gideon, the Oathsworn"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +creature|self=Gideon, the Oathsworn 5/5|command Gideon, the Oathsworn|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self>Exile|~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile",four:Some("self>Exile|~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile|2:Runeclaw Bear>Exile|3:Runeclaw Bear>Exile")}],
    "Glade Watcher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Glade Watcher",four:None}],
    "Glamorous Outlaw"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"command Glamorous Outlaw",four:None}],
    "Glarecaster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Glarecaster",four:None}],
    "Goblin Charbelcher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"topSpell",target:"A",expected:"reveal2|Opt>Library|Forest>Library|life0-1",four:None}],
    "Goblin Lyre"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"coin false|life0-3",four:Some("coin false|life0-1")}],
    "Goblin Sappers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"red",target:"",expected:"command Goblin Sappers|delayed+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"red",target:"",expected:"command Goblin Sappers|delayed+1",four:None}],
    "Goblin Welder"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Bone Saw>Graveyard|Memnite>Battlefield|Memnite=Memnite 1/1",four:None}],
    "Goldberry, River-Daughter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"Runeclaw Bear",expected:"Runeclaw Bear P1P1-1|self P1P1+1|Runeclaw Bear=Runeclaw Bear 4/4|self=Goldberry, River-Daughter 2/4",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"Runeclaw Bear",expected:"Forest>Hand",four:None}],
    "Grand Master of Flowers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [CantAttackOrBlock]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 2/2 [CantAttackOrBlock]|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"monk",target:"",expected:"reveal1|Monk of the Open Hand>Hand",four:None}],
    "Greater Gargadon"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"exile",seed:&[("TIME",5)],setup:"suspended",target:"",expected:"self TIME-1",four:None}],
    "Grimoire Thief"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"downExile",target:"",expected:"reveal1|reveal1|reveal1|public exile",four:None}],
    "Grindstone"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard")}],
    "Grist, the Hunger Tide"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Insect Token|Insect Token>Battlefield|Forest>Graveyard|Insect Token=Insect Token 1/1",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-3",four:Some("life1-3|life2-3|life3-3")}],
    "Guardian Archon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Guardian Archon 5/5 [Flying,ProtectionFrom]|command Guardian Archon",four:None}],
    "Guidelight Matrix"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"vehicle",target:"",expected:"saddled Universal Automaton",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"vehicle",target:"",expected:"Sky Skiff +creature|continuous+1",four:None}],
    "Gurzigost"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Gurzigost",four:None}],
    "Hall of Echoes"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|self=Rumbling Baloth 4/4|command Rumbling Baloth",four:None}],
    "Hall of Storm Giants"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|self=Hall of Storm Giants 7/7 [Ward]|continuous+1",four:None}],
    "Harsh Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"peek Forest",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|self=Harsh Deceiver 2/5|continuous+1|peek Forest",four:None}],
    "Harvest Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Harvest Mage",four:None}],
    "Hauntwoods Shrieker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"reveal1|face up Runeclaw Bear",four:None}],
    "Havengul Lich"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Havengul Lich",four:None}],
    "Hazduhr the Abbot"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self Shield(2)",four:None}],
    "Hazel of the Rootbloom"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"treasure",target:"",expected:"pool [2, 0, 0, 0, 0, 0]",four:None}],
    "Heart-Shaped Herb"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Runeclaw Bear P1P1+3|Runeclaw Bear>Battlefield|monarch0|Runeclaw Bear=Runeclaw Bear 5/5",four:None}],
    "Hedron Alignment"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 1/1",four:None}],
    "Heir to Dragonfire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Heir to Dragonfire 3/2|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"Heir to Dragonfire=Heir to Dragonfire 5/5 [Flying]|continuous+2",four:None}],
    "Helm of Obedience"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|self>Graveyard|~Wind Drake>Battlefield|~Wind Drake=Wind Drake 2/2 [Flying]",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|self>Graveyard|3:Wind Drake>Battlefield|3:Wind Drake=Wind Drake 2/2 [Flying]")}],
    "Heroism"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"redAttack",target:"",expected:"tap Mountain|tap Wastes|tap Wastes",four:None}],
    "Heron of Hope"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Heron of Hope 2/3 [Flying,Lifelink]|continuous+1",four:None}],
    "Hoarder's Overflow"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard",four:None}],
    "Hollowhenge Wrangler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"conjured Hollowhenge Beast|new hand Hollowhenge Beast",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"graveyard",seed:&[],setup:"conjure",target:"",expected:"conjured Hollowhenge Beast|new hand Hollowhenge Beast",four:None}],
    "Hurr Jackal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Hurr Jackal",four:None}],
    "Hydra Trainer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Hydra Trainer 3/3",four:None}],
    "Ib Halfheart, Goblin Tactician"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Goblin Token|Goblin Token>Battlefield|token Goblin Token|Goblin Token>Battlefield|Goblin Token=Goblin Token 1/1|Goblin Token=Goblin Token 1/1",four:None}],
    "Ice Cauldron"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self CHARGE+1|reveal1|Walking Corpse>Exile|command Ice Cauldron",four:None},Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"cauldron",target:"",expected:"tap self|self CHARGE-1|pool [0, 0, 0, 0, 0, 2]",four:None}],
    "Ichor Drinker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Incubator Token P1P1+2|token Incubator Token|Incubator Token>Battlefield|Incubator Token=Incubator Token",four:None}],
    "Idol of False Gods"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Eldrazi Spawn Token|Eldrazi Spawn Token>Battlefield|Eldrazi Spawn Token=Eldrazi Spawn Token 0/1",four:None}],
    "Illuminated Folio"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"reveal",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"reveal",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"reveal",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[],setup:"reveal",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:4, x:0,zone:"battlefield",seed:&[],setup:"reveal",target:"",expected:"Forest>Hand",four:None}],
    "Illusionary Mask"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|face down Memnite|Memnite= 2/2",four:None}],
    "Immolation Shaman"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Immolation Shaman 4/6 [Menace]|continuous+1",four:None}],
    "Immovable Rod"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Immovable Rod",four:None}],
    "Inalla, Archmage Ritualist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"life1-7",four:Some("life3-7")}],
    "Infected Vermin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear dmg1|Universal Automaton dmg1|Memnite dmg1|Rumbling Baloth dmg1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|life0-1|life1-1|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear dmg1|Universal Automaton dmg1|Memnite dmg1|Rumbling Baloth dmg1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|2:Runeclaw Bear dmg1|3:Runeclaw Bear dmg1|life0-1|life1-1|life2-1|life3-1|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard|~Memnite>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear dmg3|Universal Automaton dmg3|Memnite dmg3|Rumbling Baloth dmg3|self dmg3|~Rumbling Baloth dmg3|~Wind Drake dmg3|~Memnite dmg3|life0-3|life1-3|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear dmg3|Universal Automaton dmg3|Memnite dmg3|Rumbling Baloth dmg3|self dmg3|~Rumbling Baloth dmg3|~Wind Drake dmg3|~Memnite dmg3|2:Runeclaw Bear dmg3|3:Runeclaw Bear dmg3|life0-3|life1-3|life2-3|life3-3|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Infernal Denizen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite controller0",four:Some("3:Runeclaw Bear controller0")}],
    "Inniaz, the Gale Force"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"air",target:"",expected:"Wind Drake=Wind Drake 3/3 [Flying]|continuous+1",four:None}],
    "Inspired Tethermage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Jace Token|Jace Token>Battlefield|Jace Token LOYALTY+2|self P1P1+1|self=Inspired Tethermage 4/3|Jace Token=Jace Token",four:None}],
    "Inzerva, Master of Insights"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Walking Corpse>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Library|~Wind Drake>Library|scry 2/2",four:Some("~Forest>Library|~Wind Drake>Library|2:Forest>Library|2:Wind Drake>Library|3:Forest>Library|3:Wind Drake>Library|scry 2/2")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Inzerva, Master of Insights Emblem",four:None}],
    "Izzet Generatorium"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"spend",target:"",expected:"Forest>Hand",four:None}],
    "Jace, Architect of Thought"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Jace, Architect of Thought",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal3|Forest>Hand|Wind Drake>Hand|Shock>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Memnite>Exile|reveal1|~Memnite>Exile|~Memnite>Battlefield|Memnite>Battlefield|~Memnite=Memnite 1/1|Memnite=Memnite 1/1",four:Some("reveal1|Memnite>Exile|reveal1|~Memnite>Exile|reveal1|2:Memnite>Exile|reveal1|3:Memnite>Exile|3:Memnite>Battlefield|2:Memnite>Battlefield|~Memnite>Battlefield|Memnite>Battlefield|3:Memnite=Memnite 1/1|2:Memnite=Memnite 1/1|~Memnite=Memnite 1/1|Memnite=Memnite 1/1")}],
    "Jace, Ingenious Mind-Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap Runeclaw Bear|untap Universal Automaton|untap Memnite|untap Rumbling Baloth",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0",four:Some("~Memnite controller0|2:Runeclaw Bear controller0|3:Runeclaw Bear controller0")}],
    "Jace, Mirror Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 2/2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|reveal1",four:None}],
    "Jace, Multiverse Architect"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Walking Corpse>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth>Exile|reveal2|Wind Drake>Battlefield|Forest>Library|Wind Drake=Wind Drake 2/2 [Flying]",four:None}],
    "Jace, Reality Sculptor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Jace Token|Jace Token>Battlefield|Jace Token LOYALTY+3|Jace Token=Jace Token",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Jace, Reality Sculptor",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",26)],setup:"",target:"",expected:"~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile",four:Some("~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|2:Plains>Exile|2:Memnite>Exile|2:Shock>Exile|2:Wind Drake>Exile|2:Forest>Exile|2:Island>Exile|2:Plains>Exile|2:Memnite>Exile|2:Shock>Exile|2:Wind Drake>Exile|2:Forest>Exile|2:Island>Exile|2:Plains>Exile|2:Memnite>Exile|2:Shock>Exile|2:Wind Drake>Exile|2:Forest>Exile|2:Island>Exile|2:Plains>Exile|2:Memnite>Exile|2:Shock>Exile|2:Wind Drake>Exile|2:Forest>Exile|3:Plains>Exile|3:Memnite>Exile|3:Shock>Exile|3:Wind Drake>Exile|3:Forest>Exile|3:Island>Exile|3:Plains>Exile|3:Memnite>Exile|3:Shock>Exile|3:Wind Drake>Exile|3:Forest>Exile|3:Island>Exile|3:Plains>Exile|3:Memnite>Exile|3:Shock>Exile|3:Wind Drake>Exile|3:Forest>Exile|3:Island>Exile|3:Plains>Exile|3:Memnite>Exile|3:Shock>Exile|3:Wind Drake>Exile|3:Forest>Exile")}],
    "Jace, Wielder of Mysteries"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|Forest>Hand",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|Forest>Hand")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand",four:None}],
    "Jace, the Perfected Mind"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite -2/1|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear -1/2|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|Forest>Hand",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|Forest>Hand")},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|~Plains>Graveyard|~Island>Graveyard",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|3:Memnite>Graveyard|3:Plains>Graveyard|3:Island>Graveyard")}],
    "Jack-in-the-Mox"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|roll 2|pool [1, 0, 0, 0, 0, 0]",four:None}],
    "Jade Monolith"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Jade Monolith|chose Runeclaw Bear",four:None}],
    "Jade Orb of Dragonkind"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Jason Bright, Glowing Prophet"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3 [Flying]|continuous+1",four:None}],
    "Jaya Ballard, Task Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Wind Drake>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard|command Jaya Ballard, Task Mage",four:Some("3:Runeclaw Bear dmg3|3:Runeclaw Bear>Graveyard|command Jaya Ballard, Task Mage")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear dmg6|Universal Automaton dmg6|Memnite dmg6|Rumbling Baloth dmg6|self dmg6|~Rumbling Baloth dmg6|~Wind Drake dmg6|~Memnite dmg6|life0-6|life1-6|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|self>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear dmg6|Universal Automaton dmg6|Memnite dmg6|Rumbling Baloth dmg6|self dmg6|~Rumbling Baloth dmg6|~Wind Drake dmg6|~Memnite dmg6|2:Runeclaw Bear dmg6|3:Runeclaw Bear dmg6|life0-6|life1-6|life2-6|life3-6|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|self>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Jaya, Venerated Firemage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|3:Runeclaw Bear>Graveyard")}],
    "Jeska, Thrice Reborn"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Jeska, Thrice Reborn",four:None},Case { sacrifice:false,mana:false, index:1, x:2,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake dmg2|~Memnite dmg2|self LOYALTY-2|self dmg2|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("life2-2|life3-2|~Memnite dmg2|~Memnite>Graveyard")}],
    "Jetmir's Fixer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Jetmir's Fixer 3/3|continuous+1",four:None}],
    "Jhoira of the Ghitu"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Shock TIME+4",four:None}],
    "Jhoira's Timebug"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("TIME",3)],setup:"",target:"Jhoira's Timebug",expected:"self TIME-1",four:None}],
    "Jolene, the Plunder Queen"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"treasure",target:"",expected:"self P1P1+5|self=Jolene, the Plunder Queen 7/7",four:None}],
    "Kaito, Bane of Nightmares"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Kaito, Bane of Nightmares 4/5 [Ninjutsu,Hexproof]|command Emblem — Kaito, Bane of Nightmares",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|surveil 2/2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Memnite|~Memnite STUN+2",four:Some("tap 3:Runeclaw Bear|3:Runeclaw Bear STUN+2")}],
    "Kami of Jealous Thirst"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-2|life0+2",four:Some("life1-2|life2-2|life3-2|life0+2")}],
    "Kami of Whispered Hopes"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Kang the Conqueror"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|self=Kang the Conqueror 5/6 [Flying]|turns 1",four:None}],
    "Kargan Intimidator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Kargan Intimidator 3/1 [Trample]|continuous+1",four:None}],
    "Karlov's Crossbow"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"upkeep",target:"",expected:"command Karlov's Crossbow",four:None}],
    "Karn Liberated"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Exile",four:Some("3:Island>Exile")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Exile",four:Some("3:Runeclaw Bear>Exile")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Island>Hand|Mountain>Hand|Shock>Hand|Wind Drake>Hand|Wind Drake>Hand|Forest>Hand|Plains>Hand|~Rumbling Baloth>Hand|~Memnite>Hand|~Wind Drake>Hand|~Wind Drake>Hand|~Exploration>Hand|~Memnite>Hand|~Shock>Hand|step 0 Upkeep",four:Some("Island>Hand|Mountain>Hand|Shock>Hand|Wind Drake>Hand|Wind Drake>Hand|Forest>Hand|Plains>Hand|~Rumbling Baloth>Hand|~Memnite>Hand|~Wind Drake>Hand|~Wind Drake>Hand|~Exploration>Hand|~Memnite>Hand|~Shock>Hand|2:Plains>Hand|2:Runeclaw Bear>Hand|2:Memnite>Hand|2:Forest>Hand|2:Shock>Hand|2:Island>Hand|2:Wind Drake>Hand|3:Shock>Hand|3:Memnite>Hand|3:Memnite>Hand|3:Island>Hand|3:Island>Hand|3:Plains>Hand|3:Wind Drake>Hand|step 0 Upkeep")}],
    "Karn, Living Legacy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Powerstone Token|Powerstone Token>Battlefield|entered tapped Powerstone Token|Powerstone Token=Powerstone Token",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap Wastes|tap Wastes|tap Wastes|tap Forest|tap Island|tap Plains|tap Forest|tap Island|tap Plains|tap Forest|tap Island|tap Plains|tap Swamp|tap Mountain|tap Swamp|tap Mountain|tap Swamp|tap Mountain|Forest>Hand|Plains>Library|Shock>Library|Island>Library|Shock>Library|Plains>Library|Island>Library|Forest>Library|Forest>Library|Memnite>Library|Wind Drake>Library|Memnite>Library|Wind Drake>Library|Shock>Library|Memnite>Library|Plains>Library|Island>Library|Wind Drake>Library",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Karn, Living Legacy",four:None}],
    "Kasmina, Enigma Sage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Fractal Token|Fractal Token>Battlefield|Fractal Token P1P1+2|Fractal Token=Fractal Token 2/2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"topSpell",target:"",expected:"reveal1|Opt>Exile|scry 1/1|Plains>Hand|Opt>Graveyard",four:None}],
    "Katilda, Dawnhart Prime"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|self P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3|Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|Rumbling Baloth=Rumbling Baloth 5/5|self=Katilda, Dawnhart Prime 2/2 [ProtectionFrom]",four:None}],
    "Kaya the Inexorable"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear GHOSTFORM+1|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Exile",four:Some("3:Runeclaw Bear>Exile")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Kaya the Inexorable",four:None}],
    "Kaya, Geist Hunter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Deathtouch]|Universal Automaton=Universal Automaton 1/1 [Changeling,Deathtouch]|Memnite=Memnite 1/1 [Deathtouch]|Rumbling Baloth=Rumbling Baloth 4/4 [Deathtouch]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Kaya, Geist Hunter",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Exile|Shock>Exile|Island>Exile|Bone Saw>Exile|Forest>Exile|Hill Giant>Exile|Memnite>Exile|~Runeclaw Bear>Exile|~Shock>Exile|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]",four:Some("Walking Corpse>Exile|Shock>Exile|Island>Exile|Bone Saw>Exile|Forest>Exile|Hill Giant>Exile|Memnite>Exile|~Runeclaw Bear>Exile|~Shock>Exile|2:Memnite>Exile|3:Memnite>Exile|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]|Spirit Token=Spirit Token 1/1 [Flying]")}],
    "Kaya, Ghost Assassin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Exile|life0-2|delayed+1",four:Some("3:Runeclaw Bear>Exile|life0-2|delayed+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2|life0+2",four:Some("life1-2|life2-2|life3-2|life0+2")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Graveyard|Forest>Hand",four:Some("~Shock>Graveyard|2:Island>Graveyard|3:Island>Graveyard|Forest>Hand")}],
    "Kaya, Intangible Slayer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-3|life0+3",four:Some("life1-3|life2-3|life3-3|life0+3")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|scry 1/1",four:Some("Forest>Hand|Wind Drake>Hand|scry 1/1|scry 1/1|scry 1/1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Exile|token Exploration|Exploration>Battlefield|Exploration=Exploration 1/1 [Flying]",four:Some("3:Runeclaw Bear>Exile|token Runeclaw Bear|Runeclaw Bear>Battlefield|Runeclaw Bear=Runeclaw Bear 1/1 [Flying]")}],
    "Kaya, Spirits' Justice"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|surveil 2/2|Walking Corpse>Exile",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 1/1 [Flying]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth>Exile|~Memnite>Exile",four:Some("Rumbling Baloth>Exile|3:Runeclaw Bear>Exile")}],
    "Kellan, Planar Trailblazer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Detective|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Rogue|self=Kellan, Planar Trailblazer 3/2 [DoubleStrike]|continuous+1",four:None}],
    "Kenessos, Priest of Thassa"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"kraken",target:"",expected:"peek Kraken Hatchling",four:None}],
    "Keys to the House"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Island>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"room",target:"",expected:"Study // Alcove=|door Study // Alcove [false, false]",four:None}],
    "Kill-Suit Cultist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Kill-Suit Cultist",four:None}],
    "Kiora, Master of the Depths"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Memnite|untap ~Forest",four:Some("untap 3:Runeclaw Bear|untap 3:Island")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal4|Wind Drake>Hand|Forest>Hand|Shock>Graveyard|Memnite>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Octopus Token|Octopus Token>Battlefield|token Octopus Token|Octopus Token>Battlefield|token Octopus Token|Octopus Token>Battlefield|Runeclaw Bear dmg8|Octopus Token dmg2|Runeclaw Bear>Graveyard|Octopus Token=Octopus Token 8/8|Octopus Token=Octopus Token 8/8|Octopus Token=Octopus Token 8/8|command Emblem — Kiora, Master of the Depths",four:None}],
    "Kiora, the Tide's Fury"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Kraken Hatchling|new hand Kraken Hatchling",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Kiora, the Tide's Fury",four:None},Case { sacrifice:true,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton>Graveyard|token Kraken Token|Kraken Token>Battlefield|Kraken Token=Kraken Token 8/8",four:None}],
    "Knight of Dawn's Light"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Knight of Dawn's Light 3/3 [FirstStrike]|continuous+1",four:None}],
    "Knight of the Holy Nimbus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"foe",target:"",expected:"command ~Knight of the Holy Nimbus",four:None}],
    "Koh, the Face Stealer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"chose Shivan Dragon",four:None}],
    "Koma, Cosmos Serpent"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap ~Forest|command Koma, Cosmos Serpent",four:Some("tap 3:Runeclaw Bear|command Koma, Cosmos Serpent")}],
    "Koth of the Hammer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Mountain +creature|Mountain=Mountain 4/4|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 3, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Koth of the Hammer",four:None}],
    "Kylox's Voltstrider"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|continuous+1",four:None}],
    "Lair of the Hydra"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|self=Lair of the Hydra 2/2|continuous+1",four:None}],
    "Lancers en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Lancers en-Kor",four:None}],
    "Lazav, the Multifarious"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Lazav, the Multifarious 2/2",four:None}],
    "Leonardo da Vinci"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 4/4 [Changeling]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard",four:None}],
    "Lesser Werewolf"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"block",target:"",expected:"~Rumbling Baloth M0M1+1|self=Lesser Werewolf 1/4|~Rumbling Baloth=Rumbling Baloth 4/3|continuous+1",four:None}],
    "Liar's Pendulum"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal4",four:None}],
    "Likeness Looter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Walking Corpse 2/2 [Flying]",four:None}],
    "Liliana of the Dark Realms"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"swamp",target:"",expected:"reveal1|Swamp>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1",four:Some("3:Runeclaw Bear>Graveyard|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Liliana of the Dark Realms",four:None}],
    "Liliana of the Veil"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|~Shock>Graveyard",four:Some("Walking Corpse>Graveyard|~Shock>Graveyard|2:Island>Graveyard|3:Island>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal8|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard|~Island>Graveyard|~Plains>Graveyard|~Forest>Graveyard",four:Some("reveal2|3:Island>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Liliana, Dreadhorde General"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Zombie Token|Zombie Token>Battlefield|Zombie Token=Zombie Token 2/2",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|Forest>Hand|Wind Drake>Hand",four:Some("Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard|Forest>Hand|Wind Drake>Hand")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake>Graveyard|~Bone Saw>Graveyard|~Plains>Graveyard|~Forest>Graveyard",four:None}],
    "Liliana, Untouched by Death"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 1/1|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Liliana, Untouched by Death",four:None}],
    "Liliana, the Last Hope"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 0/1|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Walking Corpse>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Liliana, the Last Hope",four:None}],
    "Linessa, Zephyr Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear>Hand",four:Some("3:Runeclaw Bear>Hand")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"twin",target:"",expected:"~Rumbling Baloth>Hand|~Memnite>Hand|~Exploration>Hand|~Island>Hand",four:Some("3:Runeclaw Bear>Hand|3:Island>Hand")}],
    "Linvala, Shield of Sea Gate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Hexproof]|Universal Automaton=Universal Automaton 1/1 [Changeling,Hexproof]|Memnite=Memnite 1/1 [Hexproof]|Rumbling Baloth=Rumbling Baloth 4/4 [Hexproof]|continuous+1",four:None}],
    "Living Inferno"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear dmg1|Universal Automaton dmg1|Memnite dmg1|Rumbling Baloth dmg1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|self dmg2|self dmg1|self dmg1|self dmg4|self dmg8|self dmg4|self dmg2|self dmg1|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear dmg1|Universal Automaton dmg1|Memnite dmg1|Rumbling Baloth dmg1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|3:Runeclaw Bear dmg1|self dmg2|self dmg1|self dmg1|self dmg4|self dmg8|self dmg4|self dmg2|self dmg2|Universal Automaton>Graveyard|Memnite>Graveyard|self>Graveyard")}],
    "Lo and Li, Royal Advisors"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|Universal Automaton P1P1+1|self P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Lo and Li, Royal Advisors 4/4",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|3:Memnite>Graveyard|Universal Automaton P1P1+1|self P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Lo and Li, Royal Advisors 4/4")}],
    "Loch Larent"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 3/3|command Loch Larent",four:None}],
    "Loki, Lord of Misrule"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Rumbling Baloth 4/4",four:None}],
    "Lolth, Spider Queen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|life0-1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Spider Token|Spider Token>Battlefield|token Spider Token|Spider Token>Battlefield|Spider Token=Spider Token 2/1 [Menace,Reach]|Spider Token=Spider Token 2/1 [Menace,Reach]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Lolth, Spider Queen",four:None}],
    "Loose in the Park"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"Forest +creature|Forest=Wind Drake 2/2 [Flying,Haste]",four:None}],
    "Luck Bobblehead"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 2|token Treasure Token|Treasure Token>Battlefield|entered tapped Treasure Token|Treasure Token=Treasure Token",four:None}],
    "Lukka, Coppercoat Outcast"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|command Lukka, Coppercoat Outcast",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth>Exile|reveal24|Plains>Library|Shock>Library|Shock>Library|Island>Library|Shock>Library|Forest>Library|Forest>Library|Forest>Library|Memnite>Library|Plains>Library|Memnite>Library|Memnite>Library|Wind Drake>Library|Shock>Library|Island>Library|Memnite>Library|Plains>Library|Island>Library|Forest>Library|Island>Library|Plains>Library|Wind Drake>Library|Wind Drake>Library|Wind Drake>Library",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2|life1-1|life1-1|life1-4",four:Some("life1-2|life2-2|life3-2|life1-1|life2-1|life3-1|life1-1|life2-1|life3-1|life1-4|life2-4|life3-4")}],
    "Luxior and Shadowspear"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hex",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|continuous+9",four:Some("~Slippery Bogle=Slippery Bogle 1/1|continuous+13")}],
    "M'Odo, the Gnarled Oracle"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal4|~Memnite>Battlefield|~Forest>Library|~Wind Drake>Library|~Shock>Library|~Memnite=Memnite 1/1",four:Some("reveal4|3:Memnite>Battlefield|3:Forest>Library|3:Wind Drake>Library|3:Shock>Library|3:Memnite=Memnite 1/1")},Case { sacrifice:false,mana:false, index:1, x:2,zone:"hand",seed:&[],setup:"comm",target:"",expected:"reveal4|~Memnite>Battlefield|~Forest>Library|~Wind Drake>Library|~Shock>Library|~Memnite=Memnite 1/1",four:Some("reveal4|3:Memnite>Battlefield|3:Forest>Library|3:Wind Drake>Library|3:Shock>Library|3:Memnite=Memnite 1/1")}],
    "Mad Science Fair Project"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 2|pool1 [0, 0, 0, 0, 0, 1]",four:Some("roll 2|pool3 [0, 0, 0, 0, 0, 1]")}],
    "Maddening Imp"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"opponent",target:"",expected:"command Maddening Imp|command Maddening Imp|command Maddening Imp|delayed+3",four:None}],
    "Magar of the Magic Strings"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Shock>Battlefield|face down Shock|Shock= 3/3|command Magar of the Magic Strings|continuous+1",four:None}],
    "Magnetic Web"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite MAGNET+1",four:Some("3:Runeclaw Bear MAGNET+1")}],
    "Magus of the Balance"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Runeclaw Bear>Graveyard",four:Some("Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|~Island>Graveyard|~Plains>Graveyard|Walking Corpse>Graveyard|Forest>Graveyard|~Shock>Graveyard|~Island>Graveyard|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard")}],
    "Magus of the Mirror"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"B",expected:"life0-4|life1+4",four:None}],
    "Mangara's Tome"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mangara's Tome",four:None}],
    "Marina Vendrell"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"room",target:"",expected:"Study // Alcove=|door Study // Alcove [false, false]",four:None}],
    "Mariposa Military Base"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Master of the Wild Hunt"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hunt",target:"",expected:"tap Universal Automaton|~Memnite dmg1|Universal Automaton dmg1|Universal Automaton>Graveyard|~Memnite>Graveyard",four:Some("tap Universal Automaton|3:Runeclaw Bear dmg1|Universal Automaton dmg1|Universal Automaton>Graveyard")}],
    "Melira, the Living Cure"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"delayed+1",four:None}],
    "Memory Vessel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile|~Forest>Exile|~Wind Drake>Exile|~Shock>Exile|~Memnite>Exile|~Plains>Exile|~Island>Exile|~Forest>Exile|command Memory Vessel",four:Some("Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile|~Forest>Exile|~Wind Drake>Exile|~Shock>Exile|~Memnite>Exile|~Plains>Exile|~Island>Exile|~Forest>Exile|2:Forest>Exile|2:Wind Drake>Exile|2:Shock>Exile|2:Memnite>Exile|2:Plains>Exile|2:Island>Exile|2:Forest>Exile|3:Forest>Exile|3:Wind Drake>Exile|3:Shock>Exile|3:Memnite>Exile|3:Plains>Exile|3:Island>Exile|3:Forest>Exile|command Memory Vessel")}],
    "Merieke Ri Berit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite controller0|command Merieke Ri Berit",four:Some("3:Runeclaw Bear controller0|command Merieke Ri Berit")}],
    "Merseine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"self NET-1",four:None}],
    "Midnight Clock"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self HOUR+1",four:None}],
    "Mimeoplasm, Revered One"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"exile",target:"",expected:"self=Walking Corpse 5/5",four:None}],
    "Mimic Vat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"token Walking Corpse|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2 [Haste]",four:None}],
    "Minas Morgul, Dark Fortress"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite SHADOW+1|~Memnite=Memnite 1/1 [Shadow]|continuous+1",four:Some("3:Runeclaw Bear SHADOW+1|3:Runeclaw Bear=Runeclaw Bear 2/2 [Shadow]|continuous+1")}],
    "Mine Layer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest MINE+1",four:Some("3:Island MINE+1")}],
    "Minsc & Boo, Timeless Heroes"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"hasteC",target:"",expected:"Raging Goblin P1P1+3|Raging Goblin=Raging Goblin 4/4 [Haste]",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|life0-2",four:None}],
    "Mirror Universe"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"B",expected:"life0-4|life1+4",four:None}],
    "Mirror of Fate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Island>Exile|Plains>Exile|Memnite>Exile|Shock>Exile|Wind Drake>Exile|Forest>Exile|Island>Exile|Plains>Exile|Memnite>Exile|Shock>Exile|Wind Drake>Exile|Forest>Exile|Island>Exile|Plains>Exile|Memnite>Exile|Shock>Exile|Wind Drake>Exile|Forest>Exile|Island>Exile|Plains>Exile|Memnite>Exile|Shock>Exile|Wind Drake>Exile|Forest>Exile",four:None}],
    "Mirrorwood Treefolk"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mirrorwood Treefolk",four:None}],
    "Misleading Signpost"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None}],
    "Mistrise Village"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mistrise Village",four:None}],
    "Mizzium Transreliquat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Bone Saw=Mizzium Transreliquat",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Bone Saw=Mizzium Transreliquat",four:None}],
    "Mogg Assassin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|coin false|~Memnite>Graveyard",four:Some("tap self|coin false|3:Runeclaw Bear>Graveyard")}],
    "Mondo Gecko"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Mondo Gecko 2/3 [HexproofFrom]|continuous+1",four:None}],
    "Mondrak, Glory Dominus"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self INDESTRUCTIBLE+1|self=Mondrak, Glory Dominus 4/4 [Indestructible]",four:None}],
    "Monoxa, Midway Manager"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|self=Monoxa, Midway Manager 3/3 [Lifelink,Menace,FirstStrike]|continuous+3",four:None}],
    "Monument to Perfection"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Island>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"basic",target:"",expected:"self +Phyrexian|self +creature|self=Monument to Perfection 9/9 [Indestructible,Toxic(9)]|continuous+1",four:None}],
    "Moonlight Geist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Moonlight Geist",four:None}],
    "Mossbridge Troll"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"bigOne",target:"",expected:"self=Mossbridge Troll 25/25|continuous+1",four:None}],
    "Mox Poison"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|player0 POISON+2|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Mr. House, President and CEO"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|token Robot Token|Robot Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Robot Token=Robot Token 3/3|Treasure Token=Treasure Token",four:None}],
    "Mr. Monopoly, On the Go"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"roll 2|self LOYALTY+2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Exile|~Wind Drake>Exile|command Mr. Monopoly, On the Go",four:Some("3:Forest>Exile|3:Wind Drake>Exile|command Mr. Monopoly, On the Go")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Bone Saw>Graveyard",four:None},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",44)],setup:"",target:"",expected:"token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token",four:None}],
    "Nahiri, the Unforgiving"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Nahiri, the Unforgiving",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Exile|token Memnite|Memnite>Battlefield|Memnite=Memnite 1/1 [Haste]",four:None}],
    "Najeela, the Blade-Blossom"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"untap Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 2/2 [Trample,Lifelink,Haste]|continuous+1",four:None}],
    "Nantuko Monastery"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|self=Nantuko Monastery 4/4 [FirstStrike]|continuous+1",four:None}],
    "Narset Transcendent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"topSpell",target:"",expected:"reveal1|Opt>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"delayed+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Narset Transcendent",four:None}],
    "Narset of the Ancient Way"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+2|pool [0, 1, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard|Runeclaw Bear dmg2|Runeclaw Bear>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Narset of the Ancient Way",four:None}],
    "Nature's Blessing"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [Trample]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 2/2 [Trample]|continuous+1")}],
    "Nebuchadnezzar"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal2",four:None}],
    "Necrogen Rotpriest"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Necrogen Rotpriest 1/5 [Toxic(2),Deathtouch]|continuous+1",four:None}],
    "Nesting Grounds"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"landCounter",target:"Forest",expected:"self P1P1-1|Forest P1P1+1",four:None}],
    "Nick Fury, Agent of S.H.I.E.L.D."=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|Forest>Library|Memnite>Library|Wind Drake>Library|Island>Library|Plains>Library|Forest>Library|Shock>Library|self=Nick Fury, Agent of S.H.I.E.L.D. 4/3",four:None}],
    "Nicol Bolas, Dragon-God"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|~Rumbling Baloth>Exile",four:Some("Forest>Hand|~Rumbling Baloth>Exile|2:Island>Exile|3:Island>Exile")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"winner [PlayerId(0)]",four:None}],
    "Nicol Bolas, God-Pharaoh"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal2|~Wind Drake>Exile|~Forest>Exile|command Nicol Bolas, God-Pharaoh",four:Some("reveal2|3:Wind Drake>Exile|3:Forest>Exile|command Nicol Bolas, God-Pharaoh")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Exile|~Island>Exile",four:Some("~Shock>Exile|~Island>Exile|look2|2:Island>Exile|2:Forest>Exile|look2|3:Island>Exile|3:Forest>Exile")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg7|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg7|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile|~Bone Saw>Exile|~Exploration>Exile",four:Some("~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile|~Bone Saw>Exile|~Exploration>Exile|2:Runeclaw Bear>Exile|3:Runeclaw Bear>Exile")}],
    "Nicol Bolas, Planeswalker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Graveyard",four:Some("3:Island>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite controller0",four:Some("3:Runeclaw Bear controller0")},Case { sacrifice:true,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-7|self dmg7|Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|Forest>Graveyard|Island>Graveyard",four:None}],
    "Niko Aris"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Niko Aris",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"drawtap",target:"",expected:"~Rumbling Baloth dmg2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Shard Token|Shard Token>Battlefield|Shard Token=Shard Token",four:None}],
    "Nissa Revane"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"elf",target:"",expected:"Nissa's Chosen>Battlefield|Nissa's Chosen=Nissa's Chosen 2/3",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"elf",target:"",expected:"life0+2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"elf",target:"",expected:"Nissa's Chosen>Battlefield|Nissa's Chosen=Nissa's Chosen 2/3",four:None}],
    "Nissa of Shadowed Boughs"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes +creature|Wastes=Wastes 3/3 [Haste,Menace]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse P1P1+2|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 4/4",four:None}],
    "Nissa, Genesis Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Wind Drake|untap ~Memnite|untap Forest|untap ~Forest",four:Some("untap 2:Runeclaw Bear|untap 3:Runeclaw Bear|untap Plains|untap Wastes")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 6/6|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 7/7|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal8|Forest>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Plains>Battlefield|Island>Battlefield|Forest>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Shock>Library|Shock>Library|Forest=Forest|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Plains=Plains|Island=Island|Forest=Forest|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1",four:None}],
    "Nissa, Steward of Elements"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 2/2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Forest>Battlefield|Forest=Forest",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"hand",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap Mountain|untap Wastes|Mountain +creature|Mountain=Mountain 5/5 [Flying,Haste]|Wastes +creature|Wastes=Wastes 5/5 [Flying,Haste]|continuous+1",four:None}],
    "Nissa, Who Shakes the World"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes P1P1+3|Wastes +creature|Wastes=Wastes 3/3 [Vigilance,Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Battlefield|Forest>Battlefield|Forest>Battlefield|Forest>Battlefield|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|Forest=Forest [Indestructible]|Island=Island [Indestructible]|Swamp=Swamp [Indestructible]|Plains=Plains [Indestructible]|Mountain=Mountain [Indestructible]|Wastes=Wastes [Indestructible]|entered tapped Forest|Forest=Forest [Indestructible]|entered tapped Forest|Forest=Forest [Indestructible]|entered tapped Forest|Forest=Forest [Indestructible]|entered tapped Forest|Forest=Forest [Indestructible]|command Emblem — Nissa, Who Shakes the World",four:None}],
    "Nog, Ambitious Cadet"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Scout|self=Nog, Ambitious Cadet 3/4 [Menace]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Officer|continuous+1",four:None}],
    "Nomads en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Nomads en-Kor",four:None}],
    "Nova Pentacle"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Nova Pentacle",four:None}],
    "Ob Nixilis Reignited"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|life0-1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command ~Emblem — Ob Nixilis Reignited",four:Some("command 3:Emblem — Ob Nixilis Reignited")}],
    "Ob Nixilis of the Black Oath"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-1|life0+1",four:Some("life1-1|life2-1|life3-1|life0+3")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Demon Token|Demon Token>Battlefield|life0-2|Demon Token=Demon Token 5/5 [Flying]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Ob Nixilis of the Black Oath",four:None}],
    "Ob Nixilis, the Adversary"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Graveyard|life0+2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Devil Token|Devil Token>Battlefield|Devil Token=Devil Token 1/1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Hand|~Wind Drake>Hand|~Shock>Hand|~Memnite>Hand|~Plains>Hand|~Island>Hand|~Forest>Hand|life1-7",four:Some("3:Forest>Hand|3:Wind Drake>Hand|3:Shock>Hand|3:Memnite>Hand|3:Plains>Hand|3:Island>Hand|3:Forest>Hand|life3-7")}],
    "Oblivion Stone"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest FATE+1",four:Some("3:Runeclaw Bear FATE+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard",four:Some("Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Obsidian Fireheart"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest BLAZE+1|continuous+1",four:Some("3:Island BLAZE+1|continuous+1")}],
    "Oft-Nabbed Goat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"foe",target:"",expected:"~Wind Drake>Hand|self controller1|self M1M1+1|self=Oft-Nabbed Goat -1/4",four:None}],
    "Oko, the Trickster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth P1P1+2|Rumbling Baloth=Rumbling Baloth 6/6",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +creature|self=Rumbling Baloth 4/4|self Shield(9999)",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 10/10 [Trample]|Universal Automaton=Universal Automaton 10/10 [Changeling,Trample]|Memnite=Memnite 10/10 [Trample]|Rumbling Baloth=Rumbling Baloth 10/10 [Trample]|continuous+1",four:None}],
    "Opal-Eye, Konda's Yojimbo"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Opal-Eye, Konda's Yojimbo",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self Shield(1)",four:None}],
    "Oracle en-Vec"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"delayed+1|chose ~Rumbling Baloth|chose ~Wind Drake|chose ~Memnite",four:Some("delayed+1|chose 3:Runeclaw Bear")}],
    "Oracle's Attendants"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Oracle's Attendants",four:None}],
    "Orcish Captain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"coin false|self>Graveyard|continuous+1",four:None}],
    "Orcish Healer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Orcish Healer",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"regen ~Rumbling Baloth",four:Some("regen 3:Runeclaw Bear")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"regen ~Rumbling Baloth",four:Some("regen 3:Runeclaw Bear")}],
    "Oriss, Samite Guardian"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Oriss, Samite Guardian",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"twin",target:"",expected:"command Oriss, Samite Guardian",four:None}],
    "Osteomancer Adept"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Osteomancer Adept",four:None}],
    "Otherworldly Escort"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("CHARGE",3)],setup:"damaged",target:"",expected:"~Rumbling Baloth>Graveyard",four:None}],
    "Outrider en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Outrider en-Kor",four:None}],
    "Owen Grady, Raptor Trainer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton MENACE+1|Universal Automaton=Universal Automaton 1/1 [Changeling,Menace]",four:None}],
    "Ozolith, the Shattered Spire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2",four:None}],
    "Pampered Loamfrill"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"conjured Rumbling Baloth|continuous+1",four:None}],
    "Pardic Miner"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Pardic Miner",four:None}],
    "Pendant of Prosperity"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Forest>Battlefield|Wind Drake>Hand|Forest>Battlefield|Forest=Forest|Forest=Forest",four:None}],
    "Peregrin Took"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"food",target:"",expected:"Forest>Hand",four:None}],
    "Personal Incarnation"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Personal Incarnation",four:None}],
    "Phantasmal Mount"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Phantasmal Mount 2/2 [Flying,Flying]|delayed+2|continuous+1",four:None}],
    "Phial of Galadriel"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Phyrexian Portal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile",four:None}],
    "Phyrexian Scrapyard"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"conjured Phyrexian Scrapyard|new hand Phyrexian Scrapyard",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"yard",target:"",expected:"Soul of New Phyrexia>Battlefield|conjured Soul of New Phyrexia|Soul of New Phyrexia=Soul of New Phyrexia 6/6 [Trample]",four:None}],
    "Phyrexian Splicer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Wind Drake=Wind Drake 2/2|~Memnite=Memnite 1/1 [Flying]|continuous+2",four:Some("~Wind Drake=Wind Drake 2/2|3:Runeclaw Bear=Runeclaw Bear 2/2 [Flying]|continuous+2")}],
    "Plagon, Lord of the Beach"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Plagon, Lord of the Beach",four:None}],
    "Plague Boiler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self PLAGUE+1",four:None}],
    "Polukranos, Unchained"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"",target:"",expected:"~Memnite dmg5|self P1P1-1|~Memnite>Graveyard|self=Polukranos, Unchained 4/4 [EtbCounterIf,EtbCounterIf,Escape]",four:Some("3:Runeclaw Bear dmg5|self P1P1-2|3:Runeclaw Bear>Graveyard|self=Polukranos, Unchained 3/3 [EtbCounterIf,EtbCounterIf,Escape]")}],
    "Polukranos, World Eater"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|~Rumbling Baloth dmg1|~Wind Drake dmg1|self dmg4|self dmg2|self=Polukranos, World Eater 7/7",four:None}],
    "Polygraph Orb"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-3",four:Some("life1-3|life2-3|life3-3")}],
    "Power Plant Worker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Power Plant Worker 6/6|continuous+1",four:None}],
    "Prairie Dog"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Prairie Dog",four:None}],
    "Preston, the Vanisher"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"~Exploration>Exile",four:Some("3:Runeclaw Bear>Exile")}],
    "Prize Pig"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Professor Dellian Fel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+3",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|life0-1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Professor Dellian Fel",four:None}],
    "Professor Onyx"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0-1|Forest>Hand|Wind Drake>Graveyard|Shock>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth>Graveyard",four:Some("~Rumbling Baloth>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Shock>Graveyard|~Island>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|life1-3|life1-3|life1-3",four:Some("~Shock>Graveyard|2:Island>Graveyard|3:Island>Graveyard|~Island>Graveyard|2:Forest>Graveyard|3:Forest>Graveyard|~Wind Drake>Graveyard|life2-3|life3-3|~Memnite>Graveyard|life2-3|life3-3|life1-3|life2-3|life3-3|life1-3|life2-3|life3-3|life1-3|life2-3|life3-3")}],
    "Progenitor Exarch"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"incubate",target:"",expected:"transform Incubator Token|Incubator Token +Phyrexian|Incubator Token +creature|Incubator Token=Phyrexian Token 3/3",four:None}],
    "Puca's Eye"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"colors",target:"",expected:"Forest>Hand",four:None}],
    "Pyramids"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Pyramids",four:None}],
    "Quarum Trench Gnomes"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Quarum Trench Gnomes",four:None}],
    "Queen Kayla bin-Kroog"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2",four:None}],
    "Quintorius Kand"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 3/2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Exile|Shock>Exile|Island>Exile|Bone Saw>Exile|Forest>Exile|Hill Giant>Exile|Memnite>Exile|command Quintorius Kand|pool [0, 0, 0, 7, 0, 0]",four:None}],
    "Quintorius, Loremaster"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"command Quintorius, Loremaster",four:None}],
    "Raiding Party"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Plains>Graveyard|Plains>Graveyard|Plains>Graveyard|~Plains>Graveyard",four:None}],
    "Rainbow Knights"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Rainbow Knights 2/1 [FirstStrike]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Rainbow Knights 3/1|continuous+1",four:None}],
    "Rakdos Riteknife"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("BLOOD",5)],setup:"",target:"",expected:"~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard",four:Some("3:Island>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Rakish Revelers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"command Rakish Revelers",four:None}],
    "Ral Zarek"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapfoe",target:"~Rumbling Baloth",expected:"tap ~Forest|untap ~Rumbling Baloth",four:Some("tap 3:Runeclaw Bear|untap ~Rumbling Baloth")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg3|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"coin false|coin true|coin false|coin true|coin false|turns 2",four:None}],
    "Ral Zarek, Guest Lecturer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|surveil 2/2",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|~Shock>Graveyard",four:Some("Walking Corpse>Graveyard|~Shock>Graveyard|2:Island>Graveyard|3:Island>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1",four:None},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"coin false|coin true|coin false|coin true|coin false",four:None}],
    "Ral, Crackling Wit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Otter Token|Otter Token>Battlefield|Otter Token=Otter Token 1/1 [Prowess]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Walking Corpse>Graveyard|Forest>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|command Emblem - Ral, Crackling Wit",four:None}],
    "Rasputin Dreamweaver"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DREAM",3)],setup:"",target:"",expected:"self DREAM-1|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("DREAM",3)],setup:"",target:"",expected:"self Shield(1)",four:None}],
    "Razia, Boros Archangel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Razia, Boros Archangel",four:None}],
    "Realmbreaker, the Invasion Tree"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Forest>Battlefield|entered tapped ~Forest|~Forest=Forest|command Realmbreaker, the Invasion Tree",four:Some("3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|3:Forest>Battlefield|entered tapped 3:Forest|3:Forest=Forest|command Realmbreaker, the Invasion Tree")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"praetor",target:"",expected:"Universal Automaton>Battlefield|Universal Automaton=Universal Automaton 1/1 [Changeling]",four:None}],
    "Resourceful Defense"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"landCounter",target:"Forest",expected:"self P1P1-2|Forest P1P1+2",four:None}],
    "Rikku, Resourceful Guardian"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"~Memnite P1P1-1|self P1P1+1|self=Rikku, Resourceful Guardian 3/4|~Memnite=Memnite 3/3|command Rikku, Resourceful Guardian",four:Some("3:Runeclaw Bear P1P1-1|self P1P1+1|self=Rikku, Resourceful Guardian 3/4|3:Runeclaw Bear=Runeclaw Bear 4/4|command Rikku, Resourceful Guardian")}],
    "Rin and Seri, Inseparable"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg2|life0+2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|life0+2|3:Runeclaw Bear>Graveyard")}],
    "Ring of Ma'rûf"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Ring of Ma'rûf",four:None}],
    "Riverchurn Monument"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard",four:Some("Forest>Graveyard|Wind Drake>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard|2:Forest>Graveyard|2:Wind Drake>Graveyard|3:Forest>Graveyard|3:Wind Drake>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Memnite>Graveyard|Plains>Graveyard|Island>Graveyard|Forest>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard",four:Some("Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Memnite>Graveyard|Plains>Graveyard|Island>Graveyard|Forest>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard|2:Forest>Graveyard|3:Forest>Graveyard")}],
    "Rock Hydra"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"",target:"",expected:"self Shield(1)",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"upkeep",target:"",expected:"self P1P1+1|self=Rock Hydra 6/6 [EtbCounter(P1P1, X)]",four:None}],
    "Roiling Vortex"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Roiling Vortex",four:None}],
    "Rotating Fireplace"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("TIME",3)],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 3]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"time",target:"",expected:"Runeclaw Bear TIME+1",four:None}],
    "Rowan Kenrith"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"delayed+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapfoe",target:"B",expected:"~Rumbling Baloth dmg3",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command ~Emblem — Rowan Kenrith",four:Some("command 3:Emblem — Rowan Kenrith")}],
    "Runesword"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/2|command Runesword|delayed+1|continuous+1",four:None}],
    "S.S. Botany Bay"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self CHARGE+4",four:None}],
    "Saheeli, Filigree Master"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1|tap Universal Automaton|Wind Drake>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Thopter Token|Thopter Token>Battlefield|token Thopter Token|Thopter Token>Battlefield|Thopter Token=Thopter Token 1/1 [Flying,Haste]|Thopter Token=Thopter Token 1/1 [Flying,Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|command Emblem — Saheeli, Filigree Master",four:None}],
    "Saheeli, the Gifted"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Servo Token|Servo Token>Battlefield|Servo Token=Servo Token 1/1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Saheeli, the Gifted Affinity",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Universal Automaton|Universal Automaton>Battlefield|token Memnite|Memnite>Battlefield|token Bone Saw|Bone Saw>Battlefield|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Bone Saw=Bone Saw [Equip,Haste]",four:None}],
    "Saprazzan Skerry"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DEPLETION",3)],setup:"",target:"",expected:"tap self|self DEPLETION-1|pool [0, 2, 0, 0, 0, 0]",four:None}],
    "Sarevok's Tome"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"dungeon",target:"",expected:"reveal2|Wind Drake>Exile|Forest>Graveyard|Wind Drake>Battlefield|Wind Drake=Wind Drake 2/2 [Flying]",four:None}],
    "Sarkhan the Mad"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|token ~Dragon Token|~Dragon Token>Battlefield|~Dragon Token=Dragon Token 5/5 [Flying]",four:Some("3:Runeclaw Bear>Graveyard|token 3:Dragon Token|3:Dragon Token>Battlefield|3:Dragon Token=Dragon Token 5/5 [Flying]")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-1|self dmg1",four:None}],
    "Sarkhan the Masterless"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +Dragon|self +creature|self=Sarkhan the Masterless 4/4 [Flying]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Dragon Token|Dragon Token>Battlefield|Dragon Token=Dragon Token 4/4 [Flying]",four:None}],
    "Sarkhan, Wanderer to Shiv"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"dragonHand",target:"",expected:"continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Shivan Dragon|new hand Shivan Dragon",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg3|3:Runeclaw Bear>Graveyard")}],
    "Sarkhan, the Dragonspeaker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self +Dragon|self +creature|self=Sarkhan, the Dragonspeaker 4/4 [Flying,Indestructible,Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Sarkhan, the Dragonspeaker",four:None}],
    "Satsuki, the Living Lore"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"saga",target:"",expected:"Chapter LORE+1",four:None}],
    "Scholar of New Horizons"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"reveal1|Plains>Hand",four:None}],
    "Scorched Ruins"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 4]",four:None}],
    "Scrying Glass"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal4",four:Some("reveal2")}],
    "Seasoned Cryomancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand",four:None}],
    "Sephiroth, Fallen Hero"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"counters",target:"",expected:"self>Battlefield|entered tapped Sephiroth, Fallen Hero|Sephiroth, Fallen Hero=Sephiroth, Fallen Hero 7/5",four:None}],
    "Serra the Benevolent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"air",target:"",expected:"Wind Drake=Wind Drake 3/3 [Flying]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"air",target:"",expected:"token Angel Token|Angel Token>Battlefield|Angel Token=Angel Token 4/4 [Flying,Vigilance]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"air",target:"",expected:"command Emblem — Serra the Benevolent",four:None}],
    "Shaman en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Shaman en-Kor",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Shaman en-Kor",four:None}],
    "Shaman of Forgotten Ways"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 1, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0-35|life1-37",four:Some("life0-35|life1-37|life2-39|life3-39")}],
    "Shang-Chi, Martial Mentor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+6|self=Shang-Chi, Martial Mentor 10/10",four:None}],
    "Shattered Seraph"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"command Shattered Seraph",four:None}],
    "Shay Cormac"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hex",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|continuous+1",four:None}],
    "Shellfish Scholar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Shellfish Scholar",four:None}],
    "Shield Dancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"command Shield Dancer",four:None}],
    "Shieldmage Advocate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Hand|command Shieldmage Advocate",four:Some("3:Memnite>Hand|command Shieldmage Advocate")}],
    "Shieldmage Elder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Shieldmage Elder",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Shieldmage Elder",four:None}],
    "Shifting Woodland"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +creature|self +artifact|self=Memnite 1/1",four:None}],
    "Shilgengar, Sire of Famine"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Blood Token|Blood Token>Battlefield|Blood Token=Blood Token",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"blood",target:"",expected:"Walking Corpse FINALITY+1|Walking Corpse>Battlefield|Hill Giant FINALITY+1|Hill Giant>Battlefield|Memnite FINALITY+1|Memnite>Battlefield|Walking Corpse=Walking Corpse 2/2|Hill Giant=Hill Giant 3/3|Memnite=Memnite 1/1|continuous+1",four:None}],
    "Shimian Night Stalker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"command Shimian Night Stalker",four:None}],
    "Shuri, Wakandan Inventor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite=Bone Saw [Equip]",four:None}],
    "Sigurd, Jarl of Ravensthorpe"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"boast",target:"",expected:"Chapter LORE-1",four:None}],
    "Simic Guildmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"~Wind Drake P1P1-1|~Memnite P1P1+1|~Wind Drake=Wind Drake 4/4 [Flying]|~Memnite=Memnite 5/5",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"charm",target:"",expected:"Holy Strength on Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 3/4|~Rumbling Baloth=Rumbling Baloth 4/4",four:None}],
    "Sivitri, Dragon Master"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Sivitri, Dragon Master",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"dragon",target:"",expected:"reveal1|Shivan Dragon>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard",four:Some("Runeclaw Bear>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard")}],
    "Skrelv, Defector Mite"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth=Rumbling Baloth 4/4 [Toxic(1),HexproofFrom]|command Skrelv, Defector Mite|continuous+1",four:None}],
    "Sloppity Bilepiper"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Sloppity Bilepiper Cascade",four:None}],
    "Sokrates, Athenian Teacher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Sokrates, Athenian Teacher",four:None}],
    "Soltari Guerrillas"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Soltari Guerrillas",four:None}],
    "Sorin Markov"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|life0+2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|life0+2|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-30",four:Some("life3-30")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"control [(PlayerId(1), PlayerId(0), 5)]",four:Some("control [(PlayerId(3), PlayerId(0), 5)]")}],
    "Sorin, Imperious Bloodlord"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth=Rumbling Baloth 4/4 [Deathtouch,Lifelink]|continuous+1",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton>Graveyard|life0-3|life0+3",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"vamp",target:"",expected:"Universal Automaton>Battlefield|Universal Automaton=Universal Automaton 1/1 [Changeling]",four:None}],
    "Sorin, Vampire Lord"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 3/1|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 4/2|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|life0+4|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg4|life0+4|3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"continuous+1",four:None}],
    "Sorrow's Path"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"blocks",target:"",expected:"life0-2|Runeclaw Bear dmg2|Universal Automaton dmg2|Memnite dmg2|Rumbling Baloth dmg2|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|blocks Some([(\"~Memnite\", \"Runeclaw Bear, (\"~Rumbling Baloth\", \"Universal Automaton])",four:None}],
    "Soul Conduit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"B",expected:"life0-4|life1+4",four:Some("life1+4|life3-4")}],
    "Soul of Shandalar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-3",four:Some("life3-3")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"life1-3",four:Some("life3-3")}],
    "Soulfire Grand Master"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Soulfire Grand Master",four:None}],
    "Spara's Adjudicators"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"command Spara's Adjudicators",four:None}],
    "Spatial Binding"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Spatial Binding",four:None}],
    "Spawning Pod"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"seek",target:"",expected:"Serra Angel>Hand|Serra Angel>Battlefield|Serra Angel=Serra Angel 4/4 [Flying,Vigilance]|continuous+1",four:None}],
    "Sphinx's Tutelage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard",four:None}],
    "Spirit en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Spirit en-Kor",four:None}],
    "Staff of the Storyteller"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("STORY",3)],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Steel Hellkite"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Steel Hellkite 6/5 [Flying]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:3,zone:"battlefield",seed:&[],setup:"hit",target:"",expected:"~Wind Drake>Graveyard",four:None}],
    "Steel Squirrel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|self=Steel Squirrel 7/7|continuous+1",four:None}],
    "Stoic Star-Captain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ship",target:"",expected:"Rescue Skiff>Hand",four:None}],
    "Strixhaven Stadium"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self POINT+1|pool [0, 0, 0, 0, 0, 1]",four:None}],
    "Subversive Acolyte"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +Phyrexian|self=Subversive Acolyte 5/5 [Trample]|continuous+3",four:None}],
    "Sungold Sentinel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Sungold Sentinel 3/2 [HexproofFrom]|command Sungold Sentinel|continuous+1",four:None}],
    "Surge Engine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Surge Engine 3/2|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Surge Engine 5/4|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand",four:None}],
    "Susan Foreman"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Sword of the Paruns"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attached",target:"",expected:"tap Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 4/2|Universal Automaton=Universal Automaton 1/1 [Changeling]|Memnite=Memnite 1/1|Rumbling Baloth=Rumbling Baloth 4/4",four:None}],
    "Taii Wakeen, Perfect Shot"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Taii Wakeen, Perfect Shot",four:None}],
    "Tamiyo, Collector of Tales"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal4|Wind Drake>Hand|Forest>Graveyard|Shock>Graveyard|Memnite>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Hand",four:None}],
    "Tamiyo, Field Researcher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Tamiyo, Field Researcher",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Bone Saw|tap ~Exploration|~Bone Saw=Bone Saw [Equip,SkipNextUntap]|~Exploration=Exploration [SkipNextUntap]|continuous+1",four:Some("tap 2:Runeclaw Bear|tap 3:Runeclaw Bear|2:Runeclaw Bear=Runeclaw Bear 2/2 [SkipNextUntap]|3:Runeclaw Bear=Runeclaw Bear 2/2 [SkipNextUntap]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|command Emblem — Tamiyo, Field Researcher",four:None}],
    "Tamiyo, the Moon Sage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Forest|~Forest=Forest [SkipNextUntap]|continuous+1",four:Some("tap 3:Runeclaw Bear|3:Runeclaw Bear=Runeclaw Bear 2/2 [SkipNextUntap]|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapfoe",target:"B",expected:"~Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tamiyo, the Moon Sage",four:None}],
    "Tasha, Unholy Archmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Tasha, Unholy Archmage",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Runeclaw Bear>Battlefield|~Runeclaw Bear=Runeclaw Bear 2/2 [Ward]|continuous+1",four:Some("3:Memnite>Battlefield|3:Memnite=Memnite 1/1 [Ward]|continuous+1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal8|~Wind Drake>Battlefield|~Memnite>Battlefield|~Wind Drake>Battlefield|~Forest>Graveyard|~Shock>Graveyard|~Plains>Graveyard|~Island>Graveyard|~Forest>Graveyard|~Wind Drake=Wind Drake 2/2 [Flying]|~Memnite=Memnite 1/1|~Wind Drake=Wind Drake 2/2 [Flying]",four:Some("reveal8|3:Wind Drake>Battlefield|3:Memnite>Battlefield|3:Wind Drake>Battlefield|3:Forest>Graveyard|3:Shock>Graveyard|3:Plains>Graveyard|3:Island>Graveyard|3:Forest>Graveyard|3:Wind Drake=Wind Drake 2/2 [Flying]|3:Memnite=Memnite 1/1|3:Wind Drake=Wind Drake 2/2 [Flying]")}],
    "Tavern Scoundrel"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"coin",target:"",expected:"coin true|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token|Treasure Token=Treasure Token",four:None}],
    "Tawnos's Coffin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite>Exile|command Tawnos's Coffin",four:Some("3:Runeclaw Bear>Exile|command Tawnos's Coffin")}],
    "Tayam, Luminous Enigma"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Universal Automaton P1P1-1|Universal Automaton P1P1-1|Universal Automaton P1P1-1|Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Walking Corpse VIGILANCE+1|Walking Corpse>Battlefield|Universal Automaton=Universal Automaton 1/1 [Changeling]|Walking Corpse=Walking Corpse 2/2 [Vigilance]",four:None}],
    "Tazri, Stalwart Survivor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Memnite>Graveyard|Plains>Graveyard",four:None}],
    "Teferi, Master of Time"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"phased ~Memnite",four:Some("phased 3:Runeclaw Bear")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"turns 2",four:None}],
    "Teferi, Temporal Archmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap Runeclaw Bear|untap Universal Automaton|untap Memnite|untap ~Forest",four:Some("untap Runeclaw Bear|untap Universal Automaton|untap Memnite|untap 3:Runeclaw Bear")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Teferi, Temporal Archmage",four:None}],
    "Teferi, Timeless Voyager"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Library",four:Some("3:Runeclaw Bear>Library")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Teferi, Timeless Voyager|phased ~Rumbling Baloth|phased ~Wind Drake|phased ~Memnite",four:Some("command Teferi, Timeless Voyager|phased 3:Runeclaw Bear")}],
    "Teferi, Who Slows the Sunset"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Bone Saw|tap ~Memnite|tap ~Forest|life0+2",four:Some("tap ~Bone Saw|tap 3:Runeclaw Bear|tap 3:Island|life0+2")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Library|Shock>Library",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Teferi, Who Slows the Sunset",four:None}],
    "Tekuthal, Inquiry Dominus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Universal Automaton P1P1-1|Universal Automaton P1P1-1|Universal Automaton P1P1-1|self INDESTRUCTIBLE+1|Universal Automaton=Universal Automaton 1/1 [Changeling]|self=Tekuthal, Inquiry Dominus 3/5 [Flying,Indestructible]",four:None}],
    "Tenth District Hero"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Detective|self=Tenth District Hero 4/4 [Vigilance]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Indestructible]|Universal Automaton=Universal Automaton 1/1 [Changeling,Indestructible]|Memnite=Memnite 1/1 [Indestructible]|Rumbling Baloth=Rumbling Baloth 4/4 [Indestructible]|self=Mileva, the Stalwart 5/5 [Vigilance]|continuous+1",four:None}],
    "Tevesh Szat, Doom of Fools"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Thrull Token|Thrull Token>Battlefield|token Thrull Token|Thrull Token>Battlefield|Thrull Token=Thrull Token 0/1|Thrull Token=Thrull Token 0/1",four:None},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Forest>Hand|Wind Drake>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"cmd",target:"",expected:"~Rumbling Baloth controller0",four:None}],
    "Teyo, Aegis Adept"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"wall",target:"Wall of Wood",expected:"Wall of Wood=Wall of Wood 3/3 [Defender]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"Lumbering Lightshield>Battlefield|conjured Lumbering Lightshield|reveal1|Lumbering Lightshield=Lumbering Lightshield 1/4|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Teyo, Aegis Adept",four:None}],
    "Tezzeret the Seeker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Memnite|untap ~Bone Saw",four:None},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 5/5 [Changeling]|Memnite=Memnite 5/5|Bone Saw +creature|Bone Saw=Bone Saw 5/5 [Equip]|continuous+1",four:None}],
    "Tezzeret, Agent of Bolas"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Memnite>Hand|Forest>Library|Wind Drake>Library|Shock>Library|Plains>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Bone Saw +creature|~Bone Saw=Bone Saw 5/5 [Equip]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-6|life0+6",four:Some("life3-6|life0+6")}],
    "Tezzeret, Betrayer of Flesh"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Memnite>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Bone Saw +creature|~Bone Saw=Bone Saw 4/4 [Equip]|continuous+2",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tezzeret, Betrayer of Flesh",four:None}],
    "Tezzeret, Cruel Captain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Bone Saw",four:Some("untap 3:Runeclaw Bear")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Memnite>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tezzeret, Cruel Captain",four:None}],
    "Tezzeret, Master of Metal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal4|Memnite>Hand|Forest>Library|Wind Drake>Library|Shock>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-3",four:Some("life3-3")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|~Bone Saw controller0",four:Some("3:Runeclaw Bear controller0")}],
    "Thanos, the Mad Titan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|Universal Automaton>Graveyard|~Wind Drake>Graveyard|self=Thanos, the Mad Titan 6/6 [Deathtouch,Lifelink]",four:None}],
    "The Aetherspark"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self on Rumbling Baloth|Rumbling Baloth P1P1+1|Rumbling Baloth=Rumbling Baloth 5/5",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [10, 0, 0, 0, 0, 0]",four:None}],
    "The Ancient One"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard|Wind Drake>Graveyard|Shock>Graveyard",four:None}],
    "The Book of Exalted Deeds"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton ENLIGHTENED+1|command The Book of Exalted Deeds",four:None}],
    "The Celestus"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"day Some(false)",four:None}],
    "The Chain Veil"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command The Chain Veil",four:None}],
    "The Deck of Many Things"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 16|Forest>Hand|Wind Drake>Hand",four:None}],
    "The Earth Crystal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite P1P1+2|Rumbling Baloth P1P1+2|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6",four:None}],
    "The Eleventh Doctor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command The Eleventh Doctor",four:None}],
    "The Master, Transcendent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"mill",target:"",expected:"Wind Drake>Battlefield|Wind Drake=Wind Drake 3/3 [Flying]|continuous+1",four:None}],
    "The Millennium Calendar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("TIME",5)],setup:"",target:"",expected:"self TIME+5",four:None}],
    "The Moment"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"untap Rumbling Baloth|phased Rumbling Baloth",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"Memnite>Graveyard|Bone Saw>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|self>Graveyard",four:None}],
    "The Pandorica"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"untap ~Exploration|phased ~Exploration",four:Some("untap 3:Runeclaw Bear|phased 3:Runeclaw Bear")}],
    "The Stone Brain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"look4|reveal4|~Forest>Exile|~Forest>Exile|~Forest>Exile|~Forest>Exile",four:Some("look2|reveal1|3:Forest>Exile|reveal3|3:Forest>Exile|3:Forest>Exile|3:Forest>Exile|3:Plains>Hand")}],
    "The Tenth Doctor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"time",target:"",expected:"Runeclaw Bear TIME+1|Runeclaw Bear TIME+1|Runeclaw Bear TIME+1",four:None}],
    "The Unluckiest Planeswalker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [1, 0, 0, 0, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard",four:None}],
    "The Water Crystal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|~Plains>Graveyard|~Island>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard",four:Some("~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|~Memnite>Graveyard|~Plains>Graveyard|~Island>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard|2:Forest>Graveyard|2:Wind Drake>Graveyard|2:Shock>Graveyard|2:Memnite>Graveyard|2:Plains>Graveyard|2:Island>Graveyard|2:Forest>Graveyard|2:Wind Drake>Graveyard|3:Forest>Graveyard|3:Wind Drake>Graveyard|3:Shock>Graveyard|3:Memnite>Graveyard|3:Plains>Graveyard|3:Island>Graveyard|3:Forest>Graveyard|3:Wind Drake>Graveyard")}],
    "The Wind Crystal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Flying,Lifelink]|Universal Automaton=Universal Automaton 1/1 [Changeling,Flying,Lifelink]|Memnite=Memnite 1/1 [Flying,Lifelink]|Rumbling Baloth=Rumbling Baloth 4/4 [Flying,Lifelink]|continuous+1",four:None}],
    "Theorist's Sanctum"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Jace Token|Jace Token>Battlefield|Jace Token LOYALTY+2|Jace Token=Jace Token",four:None}],
    "Thrull Wizard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"black",target:"",expected:"tap Swamp|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2",four:None}],
    "Tibalt the Chaotic"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Crack the Earth|Runeclaw Bear>Graveyard|~Rumbling Baloth>Graveyard|Crack the Earth>Graveyard",four:Some("conjured Crack the Earth|Runeclaw Bear>Graveyard|~Rumbling Baloth>Graveyard|2:Island>Graveyard|3:Island>Graveyard|Crack the Earth>Graveyard")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Flamebreak|Runeclaw Bear dmg3|Universal Automaton dmg3|Memnite dmg3|Rumbling Baloth dmg3|~Rumbling Baloth dmg3|~Memnite dmg3|life0-3|life1-3|Flamebreak>Graveyard|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Memnite>Graveyard|command Flamebreak",four:Some("conjured Flamebreak|Runeclaw Bear dmg3|Universal Automaton dmg3|Memnite dmg3|Rumbling Baloth dmg3|~Rumbling Baloth dmg3|~Memnite dmg3|2:Runeclaw Bear dmg3|3:Runeclaw Bear dmg3|life0-3|life1-3|life2-3|life3-3|Flamebreak>Graveyard|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Memnite>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard|command Flamebreak")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Warp World|Runeclaw Bear>Library|Universal Automaton>Library|Memnite>Library|Rumbling Baloth>Library|Bone Saw>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|self>Library|Island>Exile|Forest>Exile|Tibalt the Chaotic>Exile|Wind Drake>Exile|Memnite>Exile|Plains>Exile|Memnite>Exile|Wastes>Exile|Island>Exile|Plains>Exile|Island>Exile|Shock>Exile|Mountain>Exile|Forest>Exile|Shock>Exile|Island>Exile|Island>Exile|Plains>Exile|Wind Drake>Exile|Rumbling Baloth>Exile|Forest>Exile|Runeclaw Bear>Exile|Plains>Exile|Wind Drake>Exile|~Rumbling Baloth>Library|~Wind Drake>Library|~Memnite>Library|~Bone Saw>Library|~Exploration>Library|~Island>Library|~Plains>Library|~Forest>Library|~Plains>Exile|~Shock>Exile|~Forest>Exile|~Wind Drake>Exile|~Plains>Exile|~Shock>Exile|~Memnite>Exile|~Plains>Exile|~Memnite>Exile|~Exploration>Exile|~Wind Drake>Exile|~Wind Drake>Exile|~Plains>Exile|~Memnite>Exile|~Bone Saw>Exile|~Island>Exile|~Island>Exile|~Shock>Exile|~Memnite>Exile|~Wind Drake>Exile|~Plains>Exile|~Island>Exile|Island>Battlefield|Forest>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Plains>Battlefield|Memnite>Battlefield|Wastes>Battlefield|Island>Battlefield|Plains>Battlefield|Island>Battlefield|Mountain>Battlefield|Forest>Battlefield|Island>Battlefield|Island>Battlefield|Plains>Battlefield|Wind Drake>Battlefield|Rumbling Baloth>Battlefield|Forest>Battlefield|Runeclaw Bear>Battlefield|Plains>Battlefield|Wind Drake>Battlefield|~Plains>Battlefield|~Forest>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Wind Drake>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Bone Saw>Battlefield|~Island>Battlefield|~Island>Battlefield|~Memnite>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Island>Battlefield|~Exploration>Battlefield|Tibalt the Chaotic>Library|Shock>Library|Shock>Library|~Shock>Library|~Shock>Library|~Shock>Library|Warp World>Graveyard|Island=Island|Forest=Forest|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Plains=Plains|Memnite=Memnite 1/1|Wastes=Wastes|Island=Island|Plains=Plains|Island=Island|Mountain=Mountain|Forest=Forest|Island=Island|Island=Island|Plains=Plains|Wind Drake=Wind Drake 2/2 [Flying]|Rumbling Baloth=Rumbling Baloth 4/4|Forest=Forest|Runeclaw Bear=Runeclaw Bear 2/2|Plains=Plains|Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Forest=Forest|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Memnite=Memnite 1/1|~Plains=Plains|~Memnite=Memnite 1/1|~Wind Drake=Wind Drake 2/2 [Flying]|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Memnite=Memnite 1/1|~Bone Saw=Bone Saw [Equip]|~Island=Island|~Island=Island|~Memnite=Memnite 1/1|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Island=Island|~Exploration=Exploration",four:Some("conjured Warp World|Runeclaw Bear>Library|Universal Automaton>Library|Memnite>Library|Rumbling Baloth>Library|Bone Saw>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|Forest>Library|Island>Library|Swamp>Library|Plains>Library|Mountain>Library|Wastes>Library|self>Library|Island>Exile|Forest>Exile|Tibalt the Chaotic>Exile|Wind Drake>Exile|Memnite>Exile|Plains>Exile|Memnite>Exile|Wastes>Exile|Island>Exile|Plains>Exile|Island>Exile|Shock>Exile|Mountain>Exile|Forest>Exile|Shock>Exile|Island>Exile|Island>Exile|Plains>Exile|Wind Drake>Exile|Rumbling Baloth>Exile|Forest>Exile|Runeclaw Bear>Exile|Plains>Exile|Wind Drake>Exile|~Rumbling Baloth>Library|~Wind Drake>Library|~Memnite>Library|~Bone Saw>Library|~Exploration>Library|~Island>Library|~Plains>Library|~Forest>Library|~Plains>Exile|~Shock>Exile|~Forest>Exile|~Wind Drake>Exile|~Plains>Exile|~Shock>Exile|~Memnite>Exile|~Plains>Exile|~Memnite>Exile|~Exploration>Exile|~Wind Drake>Exile|~Wind Drake>Exile|~Plains>Exile|~Memnite>Exile|~Bone Saw>Exile|~Island>Exile|~Island>Exile|~Shock>Exile|~Memnite>Exile|~Wind Drake>Exile|~Plains>Exile|~Island>Exile|2:Island>Library|2:Runeclaw Bear>Library|2:Memnite>Exile|2:Wind Drake>Exile|2:Wind Drake>Exile|2:Forest>Exile|2:Forest>Exile|2:Runeclaw Bear>Exile|2:Plains>Exile|2:Wind Drake>Exile|2:Island>Exile|2:Island>Exile|2:Memnite>Exile|2:Shock>Exile|2:Plains>Exile|2:Memnite>Exile|2:Island>Exile|2:Plains>Exile|2:Island>Exile|2:Memnite>Exile|2:Shock>Exile|2:Island>Exile|3:Island>Library|3:Runeclaw Bear>Library|3:Shock>Exile|3:Plains>Exile|3:Memnite>Exile|3:Wind Drake>Exile|3:Wind Drake>Exile|3:Island>Exile|3:Runeclaw Bear>Exile|3:Island>Exile|3:Forest>Exile|3:Forest>Exile|3:Memnite>Exile|3:Shock>Exile|3:Island>Exile|3:Memnite>Exile|3:Plains>Exile|3:Wind Drake>Exile|3:Shock>Exile|3:Plains>Exile|3:Island>Exile|3:Wind Drake>Exile|Island>Battlefield|Forest>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Plains>Battlefield|Memnite>Battlefield|Wastes>Battlefield|Island>Battlefield|Plains>Battlefield|Island>Battlefield|Mountain>Battlefield|Forest>Battlefield|Island>Battlefield|Island>Battlefield|Plains>Battlefield|Wind Drake>Battlefield|Rumbling Baloth>Battlefield|Forest>Battlefield|Runeclaw Bear>Battlefield|Plains>Battlefield|Wind Drake>Battlefield|~Plains>Battlefield|~Forest>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Wind Drake>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Memnite>Battlefield|~Bone Saw>Battlefield|~Island>Battlefield|~Island>Battlefield|~Memnite>Battlefield|~Wind Drake>Battlefield|~Plains>Battlefield|~Island>Battlefield|2:Memnite>Battlefield|2:Wind Drake>Battlefield|2:Wind Drake>Battlefield|2:Forest>Battlefield|2:Forest>Battlefield|2:Runeclaw Bear>Battlefield|2:Plains>Battlefield|2:Wind Drake>Battlefield|2:Island>Battlefield|2:Island>Battlefield|2:Memnite>Battlefield|2:Plains>Battlefield|2:Memnite>Battlefield|2:Island>Battlefield|2:Plains>Battlefield|2:Island>Battlefield|2:Memnite>Battlefield|2:Island>Battlefield|3:Plains>Battlefield|3:Memnite>Battlefield|3:Wind Drake>Battlefield|3:Wind Drake>Battlefield|3:Island>Battlefield|3:Runeclaw Bear>Battlefield|3:Island>Battlefield|3:Forest>Battlefield|3:Forest>Battlefield|3:Memnite>Battlefield|3:Island>Battlefield|3:Memnite>Battlefield|3:Plains>Battlefield|3:Wind Drake>Battlefield|3:Plains>Battlefield|3:Island>Battlefield|3:Wind Drake>Battlefield|~Exploration>Battlefield|Tibalt the Chaotic>Library|Shock>Library|Shock>Library|~Shock>Library|~Shock>Library|~Shock>Library|2:Shock>Library|2:Shock>Library|3:Shock>Library|3:Shock>Library|3:Shock>Library|Warp World>Graveyard|Island=Island|Forest=Forest|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Plains=Plains|Memnite=Memnite 1/1|Wastes=Wastes|Island=Island|Plains=Plains|Island=Island|Mountain=Mountain|Forest=Forest|Island=Island|Island=Island|Plains=Plains|Wind Drake=Wind Drake 2/2 [Flying]|Rumbling Baloth=Rumbling Baloth 4/4|Forest=Forest|Runeclaw Bear=Runeclaw Bear 2/2|Plains=Plains|Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Forest=Forest|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Memnite=Memnite 1/1|~Plains=Plains|~Memnite=Memnite 1/1|~Wind Drake=Wind Drake 2/2 [Flying]|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Memnite=Memnite 1/1|~Bone Saw=Bone Saw [Equip]|~Island=Island|~Island=Island|~Memnite=Memnite 1/1|~Wind Drake=Wind Drake 2/2 [Flying]|~Plains=Plains|~Island=Island|2:Memnite=Memnite 1/1|2:Wind Drake=Wind Drake 2/2 [Flying]|2:Wind Drake=Wind Drake 2/2 [Flying]|2:Forest=Forest|2:Forest=Forest|2:Runeclaw Bear=Runeclaw Bear 2/2|2:Plains=Plains|2:Wind Drake=Wind Drake 2/2 [Flying]|2:Island=Island|2:Island=Island|2:Memnite=Memnite 1/1|2:Plains=Plains|2:Memnite=Memnite 1/1|2:Island=Island|2:Plains=Plains|2:Island=Island|2:Memnite=Memnite 1/1|2:Island=Island|3:Plains=Plains|3:Memnite=Memnite 1/1|3:Wind Drake=Wind Drake 2/2 [Flying]|3:Wind Drake=Wind Drake 2/2 [Flying]|3:Island=Island|3:Runeclaw Bear=Runeclaw Bear 2/2|3:Island=Island|3:Forest=Forest|3:Forest=Forest|3:Memnite=Memnite 1/1|3:Island=Island|3:Memnite=Memnite 1/1|3:Plains=Plains|3:Wind Drake=Wind Drake 2/2 [Flying]|3:Plains=Plains|3:Island=Island|3:Wind Drake=Wind Drake 2/2 [Flying]|~Exploration=Exploration")}],
    "Tibalt, Wicked Tormentor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"conjure",target:"",expected:"conjured Forge Devil|Forge Devil>Exile|command Tibalt, Wicked Tormentor|pool [0, 0, 0, 2, 0, 0]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-4|Walking Corpse>Graveyard|Forest>Hand",four:Some("life3-4|Walking Corpse>Graveyard|Forest>Hand")},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Devil Token|Devil Token>Battlefield|token Devil Token|Devil Token>Battlefield|Devil Token=Devil Token 1/1|Devil Token=Devil Token 1/1",four:None}],
    "Tidal Control"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"countered|Shock>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"countered|Shock>Graveyard",four:None}],
    "Tidal Flats"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"block",target:"",expected:"tap Wastes",four:None}],
    "Tocasia, Dig Site Mentor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Bone Saw>Battlefield|Memnite>Battlefield|Bone Saw=Bone Saw [Equip]|Memnite=Memnite 1/1",four:None}],
    "Tome of the Infinite"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"conjured Duress|continuous+1|new hand Duress",four:None}],
    "Tomik, Orzhov Lawmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"~Memnite=Memnite 4/4 [Flying]|continuous+1",four:Some("3:Runeclaw Bear=Runeclaw Bear 5/5 [Flying]|continuous+1")}],
    "Torgal, A Fine Hound"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Treasure Chest"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token|Treasure Token=Treasure Token",four:None}],
    "Trench Behemoth"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Trench Behemoth 7/7 [Hexproof]|continuous+1",four:None}],
    "Tromell, Seymour's Butler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"enter",target:"",expected:"Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite P1P1+1|Memnite=Memnite 6/6|Memnite=Memnite 6/6|Memnite=Memnite 6/6|Memnite=Memnite 6/6",four:None}],
    "Troop of Ponies"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal2|Island>Library|Plains>Library|Island>Battlefield|Plains>Hand|entered tapped Island|Island=Island",four:None}],
    "Tusk and Whiskers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"player0 TICKET+1",four:None}],
    "Twinning Staff"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"copy spell|copy spell|life0-2|Shock>Graveyard|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard",four:None}],
    "Ugin, Eye of the Storms"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+3|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 0, 0, 3]",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal4|Memnite>Exile|Memnite>Exile|Memnite>Exile|Memnite>Exile|command Ugin, Eye of the Storms",four:None}],
    "Ulasht, the Hate Seed"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"",target:"",expected:"token Saproling Token|Saproling Token>Battlefield|Saproling Token=Saproling Token 1/1",four:None}],
    "Underdark Rift"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]",four:None},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 6|~Bone Saw>Library",four:Some("roll 6|3:Runeclaw Bear>Library")}],
    "Urianger Augurelt"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Urianger Augurelt",four:None}],
    "Urtet, Remnant of Memnarch"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton P1P1+3|self P1P1+3|Universal Automaton=Universal Automaton 4/4 [Changeling]|self=Urtet, Remnant of Memnarch 5/5",four:None}],
    "Urza's Science Fair Project"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 2|command Urza's Science Fair Project Effect",four:None}],
    "Urza's Sylex"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"walker",target:"",expected:"tap Wastes|tap Forest|reveal1|Jace Beleren>Hand|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard|chose ~Island|chose ~Plains|chose ~Forest",four:Some("tap Wastes|tap Forest|reveal1|Jace Beleren>Hand|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard|2:Runeclaw Bear>Graveyard|3:Runeclaw Bear>Graveyard|chose 3:Island")}],
    "Vassal's Duty"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"whiteC",target:"",expected:"command Vassal's Duty",four:None}],
    "Venser, Visionary Traveler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes>Exile|delayed+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Hand",four:Some("~Exploration>Hand|2:Runeclaw Bear>Hand|3:Runeclaw Bear>Hand")}],
    "Venser, the Sojourner"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self>Exile|delayed+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Venser, the Sojourner",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Venser, the Sojourner",four:None}],
    "Vexing Arcanix"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|~Forest>Graveyard|life1-2",four:Some("reveal1|3:Forest>Graveyard|life3-2")}],
    "Villainous Syndication"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|self PLAN+1",four:None}],
    "Viper, Cruel Conspirator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/3|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Lifelink]|continuous+1",four:None}],
    "Vivien Reid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|Forest>Hand|Memnite>Library|Wind Drake>Library|Shock>Library",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Graveyard",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4 [Vigilance,Trample,Indestructible]|Universal Automaton=Universal Automaton 3/3 [Changeling,Vigilance,Trample,Indestructible]|Memnite=Memnite 3/3 [Vigilance,Trample,Indestructible]|Rumbling Baloth=Rumbling Baloth 6/6 [Vigilance,Trample,Indestructible]|command Emblem — Vivien Reid",four:None}],
    "Vivien, Monsters' Advocate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Beast Token|Beast Token>Battlefield|Beast Token VIGILANCE+1|Beast Token=Beast Token 3/3 [Vigilance]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Vivien, Monsters' Advocate",four:None}],
    "Vodalian War Machine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Vodalian War Machine",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Vodalian War Machine 2/5 [Defender]|command Vodalian War Machine|continuous+1",four:None}],
    "Vohar, Vodalian Desecrator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Vohar, Vodalian Desecrator",four:None}],
    "Volatile Orbit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Adagia, Windswept Bastion>Battlefield|Adagia, Windswept Bastion CHARGE+8|conjured Adagia, Windswept Bastion|entered tapped Adagia, Windswept Bastion|Adagia, Windswept Bastion=Adagia, Windswept Bastion",four:None}],
    "Volrath's Laboratory"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Creature Token|Creature Token>Battlefield|Creature Token=Creature Token 2/2",four:None}],
    "Voodoo Doll"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[("PIN",2)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg2|3:Runeclaw Bear>Graveyard")}],
    "Vorpal Sword"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"continuous+1",four:None}],
    "Vraska, Betrayal's Sting"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|life0-1|self LOYALTY+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Vraska, Betrayal's Sting",four:Some("3:Runeclaw Bear +artifact|command Vraska, Betrayal's Sting")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"player1 POISON+9",four:Some("player3 POISON+9")}],
    "Vraska, Relic Seeker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Pirate Token|Pirate Token>Battlefield|Pirate Token=Pirate Token 2/2 [Menace]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Graveyard|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token",four:Some("3:Runeclaw Bear>Graveyard|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-39",four:Some("life3-39")}],
    "Vraska, Scheming Gorgon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/2|Universal Automaton=Universal Automaton 2/1 [Changeling]|Memnite=Memnite 2/1|Rumbling Baloth=Rumbling Baloth 5/4|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard",four:Some("3:Runeclaw Bear>Graveyard")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Deathtouch]|Universal Automaton=Universal Automaton 1/1 [Changeling,Deathtouch]|Memnite=Memnite 1/1 [Deathtouch]|Rumbling Baloth=Rumbling Baloth 4/4 [Deathtouch]|continuous+1",four:None}],
    "Vronos, Masked Inquisitor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"delayed+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Hand",four:Some("~Exploration>Hand|2:Runeclaw Bear>Hand|3:Runeclaw Bear>Hand")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Bone Saw +creature|Bone Saw=Bone Saw 9/9 [Equip,Vigilance,Indestructible]|command Vronos, Masked Inquisitor|continuous+1",four:None}],
    "Walking Bulwark"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Walking Bulwark 0/3 [Defender,Haste]|command Walking Bulwark|continuous+1",four:None}],
    "Walking Sponge"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"~Wind Drake",expected:"~Wind Drake=Wind Drake 2/2|continuous+1",four:None}],
    "Wand of Ith"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|life1-3",four:Some("reveal1|life3-1")}],
    "Wand of Wonder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 16|reveal3|~Shock>Exile|~Forest>Library|~Wind Drake>Library|life0-2|~Shock>Graveyard",four:Some("roll 16|reveal3|~Shock>Exile|~Forest>Library|~Wind Drake>Library|reveal3|2:Shock>Exile|2:Forest>Library|2:Wind Drake>Library|reveal3|3:Shock>Exile|3:Forest>Library|3:Wind Drake>Library|life0-2|2:Shock>Graveyard|life0-2|~Shock>Graveyard")}],
    "War Cadence"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command War Cadence",four:None}],
    "Ward of Piety"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"command Ward of Piety",four:None}],
    "Warden of the First Tree"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self +Warrior|self=Warden of the First Tree 3/3|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self=Warden of the First Tree 3/3 [Trample,Lifelink]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"levels",target:"",expected:"self P1P1+5|self=Warden of the First Tree 8/8 [Trample,Lifelink]",four:None}],
    "Warrior en-Kor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Warrior en-Kor",four:None}],
    "Wayta, Trainer Prodigy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear dmg1|self dmg2",four:None}],
    "Weapon Rack"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",5)],setup:"",target:"",expected:"self P1P1-1|~Memnite P1P1+1|~Memnite=Memnite 2/2",four:Some("self P1P1-1|3:Runeclaw Bear P1P1+1|3:Runeclaw Bear=Runeclaw Bear 3/3")}],
    "Whip of Erebos"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1 [Lifelink,Haste]|command Whip of Erebos|delayed+1|continuous+1",four:None}],
    "Whipgrass Entangler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Whipgrass Entangler",four:None}],
    "Whippoorwill"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [NoRedirect]|command Whippoorwill",four:Some("3:Runeclaw Bear=Runeclaw Bear 2/2 [NoRedirect]|command Whippoorwill")}],
    "Whirlpool Warrior"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Library|Forest>Library|Memnite>Library|Shock>Library|Forest>Hand|Island>Hand|Plains>Hand|Plains>Hand|Walking Corpse>Hand|~Shock>Library|~Island>Library|~Wind Drake>Library|~Memnite>Library|~Wind Drake>Hand|~Plains>Hand|~Wind Drake>Hand|~Plains>Hand|~Forest>Hand",four:Some("Walking Corpse>Library|Forest>Library|Memnite>Library|Shock>Library|Forest>Hand|Island>Hand|Plains>Hand|Plains>Hand|Walking Corpse>Hand|~Shock>Library|~Island>Library|~Wind Drake>Library|~Memnite>Library|~Wind Drake>Hand|~Plains>Hand|~Wind Drake>Hand|~Plains>Hand|~Forest>Hand|2:Island>Library|2:Forest>Library|2:Memnite>Hand|2:Shock>Hand|2:Shock>Hand|3:Island>Library|3:Forest>Library|3:Memnite>Hand|3:Wind Drake>Hand|3:Wind Drake>Hand")}],
    "Whtz, the Bibliophile"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|life0+1",four:None}],
    "Will Kenrith"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake=Wind Drake 0/3|~Memnite=Memnite 0/3|continuous+1",four:Some("2:Runeclaw Bear=Runeclaw Bear 0/3|3:Runeclaw Bear=Runeclaw Bear 0/3|continuous+1")},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Hand|~Wind Drake>Hand|command Will Kenrith",four:Some("3:Forest>Hand|3:Wind Drake>Hand|command Will Kenrith")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command ~Emblem — Will Kenrith",four:Some("command 3:Emblem — Will Kenrith")}],
    "Willing Test Subject"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"six",target:"",expected:"roll 6|self P1P1+1|self=Willing Test Subject 3/3 [Reach]",four:None}],
    "Willowdusk, Essence Seer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"life",target:"",expected:"~Memnite P1P1+3|~Memnite=Memnite 4/4",four:Some("3:Runeclaw Bear P1P1+3|3:Runeclaw Bear=Runeclaw Bear 5/5")}],
    "Wizard's Spellbook"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile|roll 16|tap Wastes|life0-2|Shock>Graveyard",four:None}],
    "Woeleecher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"minus",target:"Runeclaw Bear",expected:"Runeclaw Bear M1M1-1|life0+2|Runeclaw Bear=Runeclaw Bear 2/2",four:None}],
    "Words of War"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Words of War",four:None}],
    "Words of Wind"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Words of Wind",four:None}],
    "Worldwalker Helm"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"treasure",target:"",expected:"token Map Token|Map Token>Battlefield|token Payment|Payment>Battlefield|Map Token=Map Token|Payment=Payment",four:None}],
    "Wrenn and Realmbreaker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes +creature|Wastes=Wastes 3/3 [Vigilance,Hexproof,Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Wrenn and Realmbreaker",four:None}],
    "Wrenn and Six"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard",four:Some("3:Runeclaw Bear dmg1")},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Wrenn and Six",four:None}],
    "Xathrid Gorgon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite PETRIFICATION+1|~Memnite=Memnite 1/1 [Defender]|command Xathrid Gorgon|continuous+1",four:Some("3:Runeclaw Bear PETRIFICATION+1|3:Runeclaw Bear +artifact|3:Runeclaw Bear=Runeclaw Bear 2/2 [Defender]|command Xathrid Gorgon|continuous+1")}],
    "Yoshimaru, Beloved Companion"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Yoshimaru, Beloved Companion 4/4",four:None}],
    "Yuna, Grand Summoner"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|command Yuna, Grand Summoner|pool [0, 0, 0, 0, 1, 0]",four:None}],
    "Zabaz, the Glimmerwasp"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"",target:"",expected:"self>Graveyard|Universal Automaton P1P1+5|Universal Automaton=Universal Automaton 6/6 [Changeling]",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[("P1P1",5)],setup:"",target:"",expected:"self=Zabaz, the Glimmerwasp 5/5 [EtbCounter(P1P1, Fixed(1)),Flying]|continuous+1",four:None}],
    "Zack Fair"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",5)],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Indestructible]|continuous+1",four:None}],
    "Zameck Guildmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Zameck Guildmage",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("P1P1",3)],setup:"",target:"",expected:"Forest>Hand",four:None}],
    "Zariel, Archduke of Avernus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/2 [Haste]|Universal Automaton=Universal Automaton 2/1 [Changeling,Haste]|Memnite=Memnite 2/1 [Haste]|Rumbling Baloth=Rumbling Baloth 5/4 [Haste]|continuous+1",four:None},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Devil Token|Devil Token>Battlefield|Devil Token=Devil Token 1/1",four:None},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Zariel, Archduke of Avernus",four:None}],
    "Zealous Inquisitor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Zealous Inquisitor",four:None}],
    "Zhalfirin Crusader"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Zhalfirin Crusader",four:None}],
    "Zhao, the Moon Slayer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self CONQUEROR+1",four:None}],
    "Zimone and Dina"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Forest>Battlefield|Wind Drake>Hand|Forest>Battlefield|life1-2|life0+2|entered tapped Forest|Forest=Forest|entered tapped Forest|Forest=Forest",four:None}],
    "Zombie Boa"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Zombie Boa",four:None}],
_=>panic!("no activation plan for {n}"),
}}
fn label(g: &Game, id: ObjectId, c: ObjectId) -> String {
    if id == c {
        return "self".into();
    }
    let o = g.obj(c);
    format!(
        "{}{}",
        match o.owner.0 {
            0 => "",
            1 => "~",
            2 => "2:",
            3 => "3:",
            _ => unreachable!(),
        },
        o.card.name
    )
}
fn pick(g: &Game, t: &str) -> Target {
    match t {
        "A" => P(A),
        "B" => P(B),
        _ => O(field(
            g,
            if t.starts_with('~') { B } else { A },
            t.trim_start_matches('~'),
        )),
    }
}
fn modify(g: &mut Game, c: ObjectId) -> &mut mtg_engine::state::Obj {
    std::sync::Arc::make_mut(g.objects.iter_mut().find(|o| o.id == c).unwrap())
}
fn cast(g: &mut Game, db: &mut Db, n: &str, ts: Vec<Target>) {
    let c = g.create_card(A, db.get(n).unwrap(), Hand);
    g.refresh();
    go(g, Action::cast(c, ts))
}
fn attack(g: &mut Game, ids: &[ObjectId]) {
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: ids.iter().map(|&i| (i, P(B))).collect(),
        },
    );
    settle(g);
}
fn setup(db: &mut Db, n: &str, p: &Case, four: bool) -> (Game, ObjectId) {
    let (mut g, id) = fixture(db, n, p.zone, |f| {
        if four {
            for _ in 0..2 {
                f["players"].as_array_mut().unwrap().push(json!({"life":40,"hand":["Island","Forest"],"battlefield":["Island","Runeclaw Bear"],"graveyard":["Memnite"],"library":(["Forest","Wind Drake","Shock","Memnite","Plains","Island"].repeat(4))}))
            }
        }
        if matches!(
            n,
            "Magus of the Mirror" | "Mirror Universe" | "Soul Conduit"
        ) {
            f["players"][1]["life"] = json!(36);
        }
        let a = &mut f["players"][0];
        match p.setup {
            "levels" => {
                for _ in 0..10 {
                    plus(f, 0, "battlefield", "Snow-Covered Island");
                    plus(f, 0, "battlefield", "Swamp");
                    plus(f, 0, "battlefield", "Plains");
                }
            }
            "twin" => {
                plus(f, 0, "hand", n);
                front(f, n)
            }
            "walker" => front(f, "Jace Beleren"),
            "wall" => plus(f, 0, "battlefield", "Wall of Wood"),
            "hex" => plus(f, 1, "battlefield", "Slippery Bogle"),
            "creatureTop" => front(f, "Runeclaw Bear"),
            "enchantTop" => front(f, "Exploration"),
            "kraken" => front(f, "Kraken Hatchling"),
            "whiteEnch" => plus(f, 0, "battlefield", "Glorious Anthem"),
            "baron" => {
                for _ in 0..4 {
                    plus(f, 0, "graveyard", "Phyrexian Obliterator")
                }
            }
            "bilbo" => a["life"] = json!(112),
            "graveEnch" => plus(f, 0, "graveyard", "Exploration"),
            "ship" => {
                front(f, "Rescue Skiff");
                for _ in 0..7 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "whiteC" => plus(f, 0, "battlefield", "Isamaru, Hound of Konda"),
            "elf" => front(f, "Nissa's Chosen"),
            "topSpell" => front(f, "Opt"),
            "red" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Mountain")
                }
            }
            "monk" => front(f, "Monk of the Open Hand"),
            "vehicle" => plus(f, 0, "battlefield", "Sky Skiff"),
            "redAttack" => {
                plus(f, 0, "battlefield", "Goblin Piker");
                plus(f, 0, "battlefield", "Savannah Lions")
            }
            "reveal" => {
                for _ in 0..2 {
                    for c in [
                        "Savannah Lions",
                        "Wind Drake",
                        "Walking Corpse",
                        "Shock",
                        "Runeclaw Bear",
                    ] {
                        plus(f, 0, "hand", c)
                    }
                }
            }
            "air" => plus(f, 0, "battlefield", "Wind Drake"),
            "swamp" => front(f, "Swamp"),
            "hasteC" => plus(f, 0, "battlefield", "Raging Goblin"),
            "basic" => {
                for c in [
                    "Snow-Covered Island",
                    "Snow-Covered Mountain",
                    "Snow-Covered Plains",
                ] {
                    plus(f, 0, "battlefield", c)
                }
            }
            "bigOne" => plus(f, 0, "battlefield", "Rumbling Baloth"),
            "yard" => {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", n)
                }
            }
            "colors" => plus(f, 0, "battlefield", "Child of Alara"),
            "praetor" => front(f, "Universal Automaton"),
            "dragonHand" => plus(f, 0, "hand", "Shivan Dragon"),

            "vamp" => plus(f, 0, "hand", "Universal Automaton"),
            "seek" => {
                for c in [
                    "Isamaru, Hound of Konda",
                    "Runeclaw Bear",
                    "Wind Drake",
                    "Shivan Dragon",
                    "Serra Angel",
                ] {
                    front(f, c)
                }
            }
            "dragon" => front(f, "Shivan Dragon"),
            "grave" => {
                for _ in 0..3 {
                    plus(f, 0, "graveyard", "Walking Corpse")
                }
            }
            "snow" => plus(f, 0, "battlefield", "Snow-Covered Island"),
            "enchantment" => plus(f, 0, "battlefield", "Exploration"),
            "tribe" => {
                for _ in 0..6 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            _ => (),
        }
    });
    let mut id = id;
    if matches!(
        n,
        "Capricopian"
            | "Dakkon, Shadow Slayer"
            | "Jeska, Thrice Reborn"
            | "Mimeoplasm, Revered One"
            | "Nissa, Steward of Elements"
            | "Polukranos, Unchained"
            | "Rock Hydra"
            | "Ulasht, the Hate Seed"
            | "Zabaz, the Glimmerwasp"
    ) {
        id = g.create_card(A, db.get(n).unwrap(), Battlefield);
        modify(&mut g, id).controlled_since = 1;
    }
    for &(k, b) in p.seed {
        seed(&mut g, id, k, b);
    }
    settle(&mut g);
    let bear = field(&g, A, "Runeclaw Bear");
    let foe = field(&g, B, "Rumbling Baloth");
    let saw = field(&g, A, "Bone Saw");
    let auto = field(&g, A, "Universal Automaton");
    let forest = field(&g, A, "Forest");

    match p.setup {
        "saga" | "boast" => {
            let mut d = Db::from_texts(["Name:Chapter\nManaCost:1\nTypes:Enchantment Saga"]);
            let c = g.create_card(A, d.get("Chapter").unwrap(), Battlefield);
            seed(&mut g, c, "LORE", 2);
            if p.setup == "boast" {
                attack(&mut g, &[id])
            }
        }
        "room" => {
            let mut d=Db::from_texts(["Name:Study\nManaCost:1\nTypes:Enchantment Room\nAlternateMode:Split\nALTERNATE\nName:Alcove\nManaCost:2\nTypes:Enchantment Room"]);
            let c = g.create_card(A, d.get("Study").unwrap(), Battlefield);
            modify(&mut g, c).form.unlocked = [true, false];
        }
        "incubate" => {
            let mut d=Db::from_texts(["Name:Incubator Token\nManaCost:no cost\nTypes:Artifact Incubator\nAlternateMode:DoubleFaced\nALTERNATE\nName:Phyrexian Token\nManaCost:no cost\nTypes:Artifact Creature Phyrexian\nPT:0/0"]);
            let c = g.create_card(A, d.get("Incubator Token").unwrap(), Battlefield);
            modify(&mut g, c).token = true;
            seed(&mut g, c, "P1P1", 3);
        }
        "hunt" => {
            g.mem.objs.entry(id).or_default().remembered.push(O(auto));
        }
        "coin" => g.rng = mtg_engine::rng::Rng::new(2),
        "six" => {
            g.dev(DevOp::RigRoll { result: 6 }).unwrap();
        }
        "chosen" => g
            .mem
            .objs
            .entry(id)
            .or_default()
            .chosen_colors
            .push(mtg_engine::mana::Color::R),
        "cauldron" => {
            g = activate(&g, id, 0, None, 2).after;
            modify(&mut g, id).tapped = false;
        }
        "mill" => {
            cast(&mut g, db, "Thought Scour", vec![P(A)]);
            settle(&mut g);
        }
        "damaged" => {
            until(&mut g, |h| {
                h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            go(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, P(A))],
                },
            );
            until(&mut g, |h| {
                h.step == Step::Main2 && h.priority == Some(A) && quiet(h)
            });
        }
        "levels" => {
            for j in 0..p.index {
                g = activate(&g, id, j, None, 0).after;
            }
        }
        "attached" => {
            modify(&mut g, if n == "Sword of the Paruns" { id } else { saw }).attached_to =
                Some(bear);
        }
        "enter" => {
            for _ in 0..3 {
                cast(&mut g, db, "Memnite", vec![]);
                settle(&mut g);
            }
        }
        "blocks" => {
            attack(&mut g, &[bear, auto]);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            let m = field(&g, B, "Memnite");
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, bear), (m, auto)],
                },
            );
            settle(&mut g);
        }
        "baron" | "goat" => {
            attack(&mut g, &[id]);
            if p.setup == "goat" {
                answer(&mut g)
            }
        }
        "landCounter" => {
            for c in g.battlefield.clone() {
                seed(&mut g, c, "P1P1", 2)
            }
        }
        "corrupt" => seed(&mut g, foe, "CORRUPTION", 1),
        "suspended" => modify(&mut g, id).ext.suspended = true,
        "redAttack" => {
            let c = field(&g, A, "Goblin Piker");
            attack(&mut g, &[c]);
        }
        "air" if n == "Inniaz, the Gale Force" => {
            let c = field(&g, A, "Wind Drake");
            attack(&mut g, &[c]);
        }
        "spend" => {
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 5,
            })
            .unwrap();
            let c = g.create_card(A, db.get("Aethertide Whale").unwrap(), Battlefield);
            g.refresh();
            g = activate(&g, c, 0, None, 0).after;
        }
        "foe" => {
            until(&mut g, |h| {
                h.active == B && h.step == Step::Main1 && h.priority == Some(B) && quiet(h)
            });
        }
        "comm" => {
            id = g.add_commander(A, db.get(n).unwrap());
        }
        "drawtap" => {
            tapped(&mut g, foe);
            cast(&mut g, db, "Revitalize", vec![]);
            settle(&mut g);
        }
        "time" => seed(&mut g, bear, "TIME", 3),
        "dungeon" => {
            g.seat
                .completed
                .insert(A, vec!["Lost Mine of Phandelver".into()]);
        }
        "hit" => {
            attack(&mut g, &[id]);
            until(&mut g, |h| h.step == Step::Main2 && quiet(h))
        }
        "cmd" => g.seat.commanders.push((B, foe)),
        "black" => cast(&mut g, db, "Walking Corpse", vec![]),
        "minus" => seed(&mut g, bear, "M1M1", 1),
        "prep" => {
            let script="Name:Student\nManaCost:W\nTypes:Creature Human\nPT:2/2\nAlternateMode:Prepare\nALTERNATE\nName:Study\nManaCost:U\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1";
            let c = g.create_card(
                A,
                Db::from_texts([script]).get("Student").unwrap(),
                Battlefield,
            );
            modify(&mut g, c).controlled_since = 1;
            g.refresh();
        }
        "upkeep" => {
            for _ in 0..240 {
                if g.active == A && g.step == Step::Upkeep && quiet(&g) {
                    break;
                }
                answer(&mut g)
            }
            assert_eq!((g.step, g.active), (Step::Upkeep, A));
        }
        "opponent" => until(&mut g, |h| {
            h.active == B && h.step == Step::Main1 && h.priority == Some(A) && quiet(h)
        }),
        "tapfoe" => tapped(&mut g, foe),
        "tapped" => {
            for c in g.battlefield.clone() {
                if c != id {
                    modify(&mut g, c).tapped = true;
                }
            }
            g.dev(DevOp::Mana {
                player: A,
                colors: vec![0, 1, 2, 3, 4, 5],
                amount: 4,
            })
            .unwrap();
        }
        "counters" => {
            for c in g.battlefield.clone() {
                if c != id && g.card_view(c).power.is_some() {
                    seed(&mut g, c, "P1P1", 3)
                }
            }
        }
        "energy" => {
            seed(&mut g, bear, "P1P1", 2);
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 3,
            })
            .unwrap();
        }
        "face" => {
            modify(&mut g, bear).form.face_down = true;
            modify(&mut g, bear).form.manifested = true;
        }
        "block" => {
            let c = if n == "Tidal Flats" { bear } else { id };
            attack(&mut g, &[c]);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, c)],
                },
            );
            settle(&mut g);
        }
        "attack" => attack(&mut g, &[bear]),
        "aura" => {
            go(
                &mut g,
                Action::cast(
                    id,
                    vec![O(if n == "Loose in the Park" {
                        forest
                    } else {
                        bear
                    })],
                ),
            );
            settle(&mut g);
            id = field(&g, A, n);
            if n == "Loose in the Park" {
                let c = g.create_card(A, db.get("Wind Drake").unwrap(), Exile);
                g.mem.objs.entry(id).or_default().imprinted.push(c);
            }
        }
        "charm" => {
            cast(&mut g, db, "Holy Strength", vec![O(foe)]);
            settle(&mut g);
        }
        "food" | "blood" | "treasure" => {
            let (ty, num) = match p.setup {
                "food" => ("Food", 3),
                "blood" => ("Blood", 6),
                _ => ("Treasure", 5),
            };
            let mut temp = Db::from_texts([format!("Name:Payment\nTypes:Artifact {ty}").as_str()]);
            for _ in 0..num {
                let c = g.create_card(A, temp.get("Payment").unwrap(), Battlefield);
                modify(&mut g, c).token = true;
            }
        }
        "shock" => cast(&mut g, db, "Shock", vec![P(B)]),
        "populate" => {
            modify(&mut g, bear).token = true;
            seed(&mut g, auto, "P1P1", 1)
        }
        "death" => {
            let c = g.create_card(A, db.get("Runeclaw Bear").unwrap(), Battlefield);
            g.dev(DevOp::Move {
                card: c,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            settle(&mut g);
        }
        "life" => {
            cast(&mut g, db, "Revitalize", vec![]);
            settle(&mut g);
        }
        "downExile" => {
            attack(&mut g, &[id]);
            assert_eq!(g.player(B).exile.len(), 3);
            for &c in &g.player(B).exile {
                assert!(g.knows(A, c) && !g.knows(B, c) && !g.is_public(c));
            }
        }
        "exile" => {
            let c = g.create_card(
                A,
                db.get(
                    if matches!(n, "Forger's Foundry" | "Quintorius, Loremaster") {
                        "Shock"
                    } else if n == "Koh, the Face Stealer" {
                        "Shivan Dragon"
                    } else {
                        "Walking Corpse"
                    },
                )
                .unwrap(),
                Exile,
            );
            g.track.exiled_with.insert(c, id);
            g.mem.objs.entry(id).or_default().imprinted.push(c);
        }
        "conjure" | "yard" => {
            let names = [
                "Chained Brute",
                "Charmbreaker Devils",
                "Festival Crasher",
                "Forge Devil",
                "Frenzied Devils",
                "Havoc Jester",
                "Hellrider",
                "Hobblefiend",
                "Pitchburn Devils",
                "Sin Prodder",
                "Spiteful Prankster",
                "Tibalt's Rager",
                "Torch Fiend",
                "Brimstone Vandal",
                "Devil's Play",
                "Regal Force",
                "Hollowhenge Beast",
                "Kraken Hatchling",
                "Phyrexian Scrapyard",
                "Soul of New Phyrexia",
                "Shivan Dragon",
                "Lumbering Lightshield",
                "Ignorant Bliss",
                "Crack the Earth",
                "Blazing Volley",
                "Seething Song",
                "Dance with Devils",
                "Flamebreak",
                "Hellion Eruption",
                "Insurrection",
                "Warp World",
                "Swords to Plowshares",
                "Light of Hope",
                "Ponder",
                "Force Spike",
                "Dark Ritual",
                "Duress",
                "Lightning Bolt",
                "Assault Strobe",
                "Giant Growth",
                "Fog",
                "Adagia, Windswept Bastion",
                "Evendo, Waking Haven",
                "Kavaron, Memorial World",
                "Susur Secundi, Void Altar",
                "Uthros, Titanic Godcore",
            ];
            let raw: Vec<_> = names.iter().filter_map(|s| db.script_text(s)).collect();
            let lib = Db::from_texts(raw.iter().map(String::as_str));
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(lib)));
        }
        _ => (),
    }
    if p.setup == "counters" {
        settle(&mut g)
    }
    g.refresh();
    (g, id)
}
fn delta(g: &Game, h: &Game, id: ObjectId, events: &[Event]) -> String {
    let mut lines = vec![];
    let name = |c| label(h, id, c);
    for e in events {
        use Event::*;
        match *e {
            Mechanic {
                what: ref k,
                card: Some(c),
                ..
            } if format!("{k:?}") == "Conjured" => lines.push(format!("conjured {}", name(c))),
            ZoneChanged { from, to_zone, .. } => lines.push(format!("{}>{to_zone:?}", name(from))),
            TokenCreated { card, .. } => lines.push(format!("token {}", name(card))),
            Damage {
                target: O(c),
                amount,
                ..
            } => lines.push(format!("{} dmg{amount}", name(c))),
            LifeChanged { player, delta, .. } => lines.push(format!("life{}{delta:+}", player.0)),
            CountersAdded {
                card,
                ref kind,
                amount,
            } => lines.push(format!("{} {kind:?}+{amount}", name(card))),
            CountersRemoved {
                card,
                ref kind,
                amount,
            } => lines.push(format!("{} {kind:?}-{amount}", name(card))),
            Tapped { card } => lines.push(format!("tap {}", name(card))),
            Untapped { card } => lines.push(format!("untap {}", name(card))),
            ControlChanged { card, controller } => {
                lines.push(format!("{} controller{}", name(card), controller.0))
            }
            Attached { card, to } => lines.push(format!("{} on {}", name(card), name(to))),
            Revealed { ref cards, .. } => lines.push(format!("reveal{}", cards.len())),
            LookedAtHand { ref cards, .. } => lines.push(format!("look{}", cards.len())),
            Scried {
                surveil,
                looked,
                away,
                ..
            } => lines.push(format!(
                "{} {looked}/{away}",
                if surveil { "surveil" } else { "scry" }
            )),
            CoinFlipped { won, .. } => lines.push(format!("coin {won}")),
            DiceRolled { result, .. } => lines.push(format!("roll {result}")),
            Transformed { card } => lines.push(format!("transform {}", name(card))),
            PlayerCountersRemoved {
                player,
                ref kind,
                amount,
            } => lines.push(format!("player{} {kind:?}-{amount}", player.0)),
            PlayerCountersAdded {
                player,
                ref kind,
                amount,
            } => lines.push(format!("player{} {kind:?}+{amount}", player.0)),
            SpellCopied { .. } => lines.push("copy spell".into()),
            AbilityCopied { .. } => lines.push("copy ability".into()),
            AbilityCountered { .. } | Countered { .. } => lines.push("countered".into()),
            BecameMonarch { player } => lines.push(format!("monarch{}", player.0)),
            PreparedChanged { card, on } => lines.push(format!("{} prepared {on}", name(card))),
            TurnedFaceUp { card } => lines.push(format!("face up {}", name(card))),
            StickerPlaced { .. } => lines.push("sticker".into()),
            GameOver { ref winners } => lines.push(format!("winner {winners:?}")),
            Fizzled { source } if source == id => panic!("ability fizzled"),
            _ => (),
        }
    }
    for &c in &h.battlefield {
        let v = h.card_view(c);
        let format_view = |v: &mtg_engine::view::CardView| {
            let keywords = v
                .keywords
                .iter()
                .map(|k| {
                    let text = format!("{k:?}");
                    if text.len() > 60 {
                        text.split('(').next().unwrap().to_owned()
                    } else {
                        text
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{}{} [{}]",
                v.name,
                v.power
                    .map_or(String::new(), |p| format!(" {p}/{}", v.toughness.unwrap())),
                keywords
            )
        };
        let ch = format_view(&v);
        if !g.battlefield.contains(&c) && v.tapped {
            lines.push(format!("entered tapped {}", name(c)))
        }
        if v.face_down && (!g.battlefield.contains(&c) || !g.obj(c).form.face_down) {
            lines.push(format!("face down {}", name(c)))
        }
        if g.battlefield.contains(&c) {
            for ty in [
                "Island",
                "Warrior",
                "Goat",
                "Coward",
                "Rogue",
                "Detective",
                "Officer",
                "Dragon",
                "Phyrexian",
                "Scout",
                "Vampire",
                "Avatar",
            ] {
                if h.characteristics(c).types.has_subtype(ty)
                    && !g.characteristics(c).types.has_subtype(ty)
                {
                    lines.push(format!("{} +{ty}", name(c)))
                }
            }
            if h.characteristics(c)
                .types
                .has(mtg_engine::card::CardType::Creature)
                && !g
                    .characteristics(c)
                    .types
                    .has(mtg_engine::card::CardType::Creature)
            {
                lines.push(format!("{} +creature", name(c)))
            }
            if h.characteristics(c)
                .types
                .has(mtg_engine::card::CardType::Artifact)
                && !g
                    .characteristics(c)
                    .types
                    .has(mtg_engine::card::CardType::Artifact)
            {
                lines.push(format!("{} +artifact", name(c)))
            }
        }

        if !g.battlefield.contains(&c) || ch != format_view(&g.card_view(c)) {
            lines.push(format!("{}={ch}", name(c)));
        }
    }
    if h.obj(id).card.name == "Grimoire Thief" && g.player(B).exile.iter().all(|&c| h.is_public(c))
    {
        lines.push("public exile".into())
    }
    for &c in &h.mem.command {
        if !g.mem.command.contains(&c) {
            lines.push(format!("command {}", name(c)))
        }
    }
    if h.mem.delayed.len() > g.mem.delayed.len() {
        lines.push(format!(
            "delayed+{}",
            h.mem.delayed.len() - g.mem.delayed.len()
        ))
    }
    if h.effects.len() > g.effects.len() {
        lines.push(format!("continuous+{}", h.effects.len() - g.effects.len()))
    }
    for player in g
        .players
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, _)| PlayerId(i as _))
    {
        if h.player(player).pool.counts() != g.player(player).pool.counts() {
            lines.push(format!(
                "pool{} {:?}",
                player.0,
                h.player(player).pool.counts()
            ))
        }
    }
    if h.player(A).pool.counts() != g.player(A).pool.counts() {
        lines.push(format!("pool {:?}", h.player(A).pool.counts()))
    }
    for m in h.card_marks() {
        if matches!(
            m.what,
            mtg_engine::lasting::CardWhat::Shield(_) | mtg_engine::lasting::CardWhat::Goaded(_)
        ) {
            lines.push(format!("{} {:?}", name(m.card), m.what));
        }
    }
    for m in h.seat_marks() {
        if matches!(m.what, mtg_engine::lasting::SeatWhat::Shield(_)) {
            lines.push(format!("player{} {:?}", m.player.0, m.what));
        }
    }
    for &c in &h.battlefield {
        if !g.battlefield.contains(&c) {
            continue;
        }
        if h.obj(c).regen_shields > g.obj(c).regen_shields {
            lines.push(format!("regen {}", name(c)))
        }
        if h.obj(c).ext.harnessed && !g.obj(c).ext.harnessed {
            lines.push(format!("harnessed {}", name(c)))
        }
    }
    for player in [A, B] {
        for &c in h.player(player).library.iter().rev().take(1) {
            if g.player(player).library.last() == Some(&c) && h.knows(A, c) && !g.knows(A, c) {
                lines.push(format!("peek {}", name(c)))
            }
        }
        for &c in &h.player(player).hand {
            if c.0 as usize >= g.objects.len() && h.obj(c).moved_from.is_none() {
                lines.push(format!("new hand {}", name(c)))
            }
        }
    }
    for &c in &g.battlefield {
        if h.battlefield.contains(&c) && h.obj(c).form.face_down && !g.knows(A, c) && h.knows(A, c)
        {
            lines.push(format!("saw {}", name(c)))
        }
    }
    if h.active != g.active || h.step != g.step {
        lines.push(format!("step {} {:?}", h.active.0, h.step))
    }
    if h.combat.as_ref().map(|c| &c.blocked) != g.combat.as_ref().map(|c| &c.blocked) {
        lines.push("blocked".into())
    }
    if let Some(o) = h.mem.objs.get(&id) {
        for &c in &o.chosen_cards {
            if !g
                .mem
                .objs
                .get(&id)
                .is_some_and(|b| b.chosen_cards.contains(&c))
            {
                lines.push(format!("chose {}", name(c)))
            }
        }
    }

    if g.seat.control_next != h.seat.control_next {
        lines.push(format!("control {:?}", h.seat.control_next))
    }
    if g.day_night.day != h.day_night.day {
        lines.push(format!("day {:?}", h.day_night.day))
    }
    if g.queued_extra_turns(A) != h.queued_extra_turns(A) {
        lines.push(format!("turns {}", h.queued_extra_turns(A)))
    }
    for &c in &g.battlefield {
        if h.is_phased_out(c) && !g.is_phased_out(c) {
            lines.push(format!("phased {}", name(c)))
        }
        if h.obj(c).ext.saddled_turn != g.obj(c).ext.saddled_turn {
            lines.push(format!("saddled {}", name(c)))
        }
        if h.obj(c).form.unlocked != g.obj(c).form.unlocked {
            lines.push(format!("door {} {:?}", name(c), h.obj(c).form.unlocked))
        }
    }
    if h.combat.as_ref().map(|c| &c.blocks) != g.combat.as_ref().map(|c| &c.blocks) {
        lines.push(format!(
            "blocks {:?}",
            h.combat.as_ref().map(|c| c
                .blocks
                .iter()
                .map(|&(b, a)| (name(b), name(a)))
                .collect::<Vec<_>>())
        ))
    }
    lines
        .join("|")
        .replace("Named(\"", "")
        .replace("\")", "")
        .replace(" []", "")
}
fn run(db: &mut Db, n: &str, p: &Case, four: bool) -> String {
    let (g, id) = setup(db, n, p, four);
    assert_eq!(g.players.len(), if four { 4 } else { 2 });
    let who = if matches!(p.setup, "foe" | "goat") {
        B
    } else {
        A
    };
    let acts = if p.mana {
        g.legal_mana_actions(A, &|c| c == id)
    } else {
        g.legal_actions_of_card(who, id)
    };
    let act = acts
        .iter()
        .filter(|a| match a {
            Action::Activate {
                source,
                index,
                choices: c,
            } => {
                (n != "Ulasht, the Hate Seed" || c.modes == [1])
                    && (!matches!(
                        n,
                        "Ebon Praetor" | "Sloppity Bilepiper" | "Jason Bright, Glowing Prophet"
                    ) || !c.sacrifice.contains(&id))
                    && !c
                        .sacrifice
                        .iter()
                        .any(|u| c.targets.iter().flatten().any(|&t| t == O(*u)))
                    && *source == id
                    && !p.mana
                    && *index == p.index
                    && c.x == p.x
                    && (p.target.is_empty()
                        || c.targets.iter().flatten().any(|&u| u == pick(&g, p.target)))
            }
            Action::ActivateMana { source, index, .. } => {
                p.mana && *source == id && *index == p.index
            }
            _ => false,
        })
        .max_by_key(|a| match a {
            Action::Activate { choices: c, .. } => c.targets.iter().flatten().count(),
            _ => 0,
        })
        .unwrap_or_else(|| {
            panic!(
                "no activation {} {:?} {:?} {:?} {:?}",
                p.index,
                g.barred_abilities_of_card(A, id),
                g.priority,
                g.stack
                    .iter()
                    .map(|s| (s.source, s.card))
                    .collect::<Vec<_>>(),
                acts.iter().take(1).collect::<Vec<_>>()
            )
        });
    let mut h = g.clone();
    let mut events = h.submit(who, act.clone()).unwrap();
    if let Action::Activate { choices: c, .. } = act {
        for &card in &c.sacrifice {
            assert!(!h.battlefield.contains(&card), "unpaid sacrifice for {n}")
        }
    }
    let mut paid_sac = events
        .iter()
        .any(|e| matches!(e,Event::Sacrificed{card,player} if *player==A&&*card!=id));

    let paid = if p.mana { &g } else { &h.clone() };
    if !p.mana {
        assert!(!quiet(&h));
        events.clear();
    }
    for _ in 0..128 {
        if quiet(&h) || h.game_over.is_some() {
            break;
        }

        let a = match h.pending() {
            Decision::PickOptions {
                purpose: Purpose::CommandZone,
                ..
            } => Action::yes(false),
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::Arrange {
                purpose: Purpose::Surveil | Purpose::Scry,
                cards,
                ..
            } => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
            Decision::NameCard { .. } => Action::NameCard {
                name: if n == "Tamiyo, Collector of Tales" {
                    "Wind Drake"
                } else {
                    "Forest"
                }
                .into(),
            },
            _ => mtg_engine::scenario::default_answer(&h).unwrap().1,
        };

        events.extend(h.submit(h.pending().player().unwrap(), a).unwrap());
    }
    assert!(quiet(&h) || h.game_over.is_some());
    paid_sac |= events
        .iter()
        .any(|e| matches!(e,Event::Sacrificed{card,player} if *player==A&&*card!=id));
    if p.sacrifice {
        assert!(paid_sac, "missing sacrifice for {n}");
    }

    if !four {
        supplement(db, n, &g, id, p, &h);
    }
    if n == "Tibalt, Wicked Tormentor" && p.index == 0 {
        let c = *h.player(A).exile.last().unwrap();
        assert!(!paid.player(A).exile.contains(&c));
        assert!(h
            .legal_actions_of_card(A, c)
            .iter()
            .any(|a| matches!(a,Action::Cast{card,..} if *card==c)));
    }
    if n == "Sorin, Vampire Lord" && p.index == 2 {
        let c = field(&h, A, "Universal Automaton");
        let t = field(&h, B, "Memnite");
        assert!(!paid
            .legal_actions_of_card(A, c)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })));
        let a=h.legal_actions_of_card(A,c).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|u|*u==O(t)))).unwrap();
        go(&mut h, a);
        settle(&mut h);
        assert_eq!(h.obj(t).controller, A);
    }
    if n == "Heir to Dragonfire" && p.index == 1 {
        go(&mut h, Action::cast(id, vec![]));
        settle(&mut h);
        let c = field(&h, A, n);
        assert_eq!(pt(&h, c), (5, 5));
        assert!(has(&h, c, Flying));
    }
    if p.setup == "downExile" {
        for &c in &g.player(B).exile {
            assert!(h.is_public(c) && h.knows(B, c));
        }
    }
    delta(paid, &h, id, &events)
}
pub(crate) fn check(_g: Game, row: &Value, db: &mut Db) {
    let n = row["name"].as_str().unwrap();
    for (j, p) in plan(n).iter().enumerate() {
        for four in [false, true] {
            let expected = if four {
                p.four.unwrap_or(p.expected)
            } else {
                p.expected
            };
            assert!(!expected.is_empty());
            assert_eq!(
                run(db, n, p, four),
                expected,
                "{n} activation {} with {} players",
                j + 1,
                if four { 4 } else { 2 }
            );
        }
    }
}
fn tokens(g: &Game, ty: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).token && g.obj(c).controller == A && g.characteristics(c).types.has_subtype(ty)
        })
        .count()
}
fn supplement(db: &mut Db, n: &str, initial: &Game, id: ObjectId, p: &Case, resolved: &Game) {
    let mut g = initial.clone();
    let mut h = resolved.clone();
    let bear = field(&g, A, "Runeclaw Bear");
    let auto = field(&g, A, "Universal Automaton");
    let foe = field(&g, B, "Rumbling Baloth");
    let next = |g: &mut Game, s: Step| until(g, |g| g.step == s && quiet(g));
    let bring = |g: &mut Game, db: &mut Db, name: &str| {
        cast(g, db, name, vec![]);
        settle(g);
    };
    let destroy = |g: &mut Game, c| {
        g.dev(DevOp::Move {
            card: c,
            zone: Graveyard,
            bottom: false,
        })
        .unwrap();
        settle(g);
    };
    match n {
        "Angel of Grace"
        | "Gerrard's Hourglass Pendant"
        | "Misleading Signpost"
        | "Otherworldly Escort" => {
            let (mut g, c) = fixture(db, n, "hand", |_| {});
            next(&mut g, Step::BeginCombat);
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            field(&g, A, n);
        }
        "Karlov's Crossbow"
        | "Luxior and Shadowspear"
        | "Rakdos Riteknife"
        | "Sword of the Paruns"
        | "Vorpal Sword" => {
            let (mut g, c) = fixture(db, n, "battlefield", |_| {});
            let a = field(&g, A, "Runeclaw Bear");
            let b = field(&g, A, "Rumbling Baloth");
            g.dev(DevOp::Mana {
                player: A,
                colors: vec![2],
                amount: 6,
            })
            .unwrap();
            for target in [a, b] {
                let action=g.legal_actions_of_card(A,c).into_iter().find(|a|matches!(a,Action::Activate{index,choices,..} if *index==1&&choices.targets.iter().flatten().any(|&u|u==O(target)))).unwrap_or_else(||panic!("equip {:?}",g.legal_actions_of_card(A,c).last()));
                go(&mut g, action);
                settle(&mut g);
                assert_eq!(g.obj(c).attached_to, Some(target));
            }
            if n == "Karlov's Crossbow" {
                let count = g.battlefield.len();
                attack(&mut g, &[b]);
                assert!(!g.battlefield.contains(&c) && g.battlefield.len() + 2 == count);
            } else {
                destroy(&mut g, b);
                assert!(g.battlefield.contains(&c) && g.obj(c).attached_to.is_none());
            }
        }
        "Ozolith, the Shattered Spire" => {
            let (mut g, c) = fixture(db, n, "hand", |_| {});
            let a = g
                .legal_actions_of_card(A, c)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            go(&mut g, a);
            assert!(!quiet(&g));
            let len = g.player(A).hand.len();
            settle(&mut g);
            assert_eq!(g.player(A).hand.len(), len + 1);
            moved(&g, c, Graveyard);
        }
        "Akim, the Soaring Wind" => {
            bring(&mut g, db, "Raise the Alarm");
            assert_eq!(tokens(&g, "Bird"), 1)
        }
        "Azula, Ruthless Firebender" => {
            let before = g.player(A).hand.len();
            attack(&mut g, &[id]);
            assert_eq!(g.player(A).hand.len() + 1, before);
            assert_eq!(g.player(A).counters.get(&kind("EXPERIENCE")), Some(&1))
        }
        "Basri Ket" if p.index == 1 => {
            attack(&mut h, &[bear]);
            assert_eq!(tokens(&h, "Soldier"), 1)
        }
        "Bill the Pony" | "Rakish Revelers" | "Staff of the Storyteller" => {
            let (mut g, c) = fixture(db, n, "hand", |_| {});
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            let (t, k) = match n {
                "Bill the Pony" => ("Food", 2),
                "Rakish Revelers" => ("Citizen", 1),
                _ => ("Spirit", 1),
            };
            assert_eq!(tokens(&g, t), k);
        }
        "Camellia, the Seedmiser" => {
            let c = g.create_card(A, db.get("Bill the Pony").unwrap(), Hand);
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            let c = field(&g, A, "Bill the Pony");
            g = activate(&g, c, 0, Some(O(bear)), 0).after;
            assert_eq!(tokens(&g, "Squirrel"), 1)
        }
        "Captain Jean-Luc Picard" => {
            assert_eq!(pt(&g, bear), (3, 3));
            bring(&mut g, db, "Memnite");
            assert_eq!(tokens(&g, "Officer"), 1);
            destroy(&mut g, id);
            assert_eq!(pt(&g, bear), (2, 2))
        }
        "Cayth, Famed Mechanist" => {
            bring(&mut g, db, "Hill Giant");
            let c = field(&g, A, "Hill Giant");
            assert_eq!(count(&g, c, "P1P1") + tokens(&g, "Servo") as i32, 1)
        }
        "Costume Closet" | "Explorer's Cache" => {
            seed(&mut g, bear, "P1P1", 1);
            let k = count(&g, id, "P1P1");
            destroy(&mut g, bear);
            assert_eq!(count(&g, id, "P1P1"), k + 1)
        }
        "Dalkovan Encampment" if !p.mana => {
            attack(&mut h, &[bear]);
            assert_eq!(tokens(&h, "Warrior"), 2)
        }
        "Domri, Anarch of Bolas" if p.index == 0 => {
            assert_eq!(pt(&g, bear), (3, 2));
            destroy(&mut g, id);
            assert_eq!(pt(&g, bear), (2, 2))
        }
        "Grand Master of Flowers" if p.index == 0 => assert_eq!(pt(&g, id), (7, 7)),
        "Grist, the Hunger Tide" if p.index == 0 => {
            assert!(!g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
            let c = g.create_card(A, db.get(n).unwrap(), Hand);
            g.refresh();
            assert!(g.card_matches(
                &mtg_engine::card::ValidExpr::parse("Creature.Insect").unwrap(),
                c,
                id,
                A
            ));
        }
        "Hauntwoods Shrieker" => {
            attack(&mut g, &[id]);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).form.face_down)
                    .count(),
                2
            )
        }
        "Idol of False Gods" => {
            seed(&mut g, id, "P1P1", 7);
            destroy(&mut g, auto);
            assert_eq!(count(&g, id, "P1P1"), 8);
            assert_eq!(pt(&g, id), (8, 8))
        }
        "Inspired Tethermage" => {
            bring(&mut g, db, "Jace Beleren");
            let c = field(&g, A, "Jace Beleren");
            let k = count(&g, id, "P1P1");
            g = activate(&g, c, 0, None, 0).after;
            assert_eq!(count(&g, id, "P1P1"), k + 1)
        }
        "Jolene, the Plunder Queen" => {
            attack(&mut g, &[bear]);
            assert_eq!(tokens(&g, "Treasure"), 7)
        }
        "Kaito, Bane of Nightmares" if p.index == 0 => {
            assert_eq!(pt(&g, id), (3, 4));
            assert!(has(&g, id, Hexproof));
        }
        "Kaya the Inexorable" if p.index == 0 => {
            destroy(&mut h, bear);
            assert_eq!(tokens(&h, "Spirit"), 1)
        }
        "Koma, Cosmos Serpent" => {
            next(&mut g, Step::Upkeep);
            assert_eq!(tokens(&g, "Serpent"), 1)
        }
        "Liliana, the Last Hope" if p.index == 2 => {
            next(&mut h, Step::End);
            assert_eq!(tokens(&h, "Zombie"), 3)
        }
        "Master of the Wild Hunt" => {
            until(&mut g, |v| {
                v.active == A && v.step == Step::Upkeep && quiet(v)
            });
            assert_eq!(tokens(&g, "Wolf"), 1)
        }
        "Najeela, the Blade-Blossom" => {
            let mut x = fixture(db, n, "battlefield", |_| {}).0;
            let c = field(&x, A, "Universal Automaton");
            attack(&mut x, &[c]);
            assert_eq!(tokens(&x, "Warrior"), 1)
        }
        "Nicol Bolas, Dragon-God" if p.index == 0 => {
            bring(&mut g, db, "Jace Beleren");
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 3, .. }))
                .unwrap();
            let k = g.player(A).hand.len();
            go(&mut g, a);
            settle(&mut g);
            assert_eq!(g.player(A).hand.len(), k + 1)
        }
        "Prairie Dog" => {
            next(&mut g, Step::End);
            assert_eq!(count(&g, id, "P1P1"), 1)
        }
        "Quintorius, Loremaster" => {
            next(&mut g, Step::End);
            assert_eq!(tokens(&g, "Spirit"), 1)
        }
        "Rin and Seri, Inseparable" => {
            bring(&mut g, db, "Savannah Lions");
            assert_eq!(tokens(&g, "Dog"), 1)
        }
        "Shay Cormac" => {
            cast(&mut g, db, "Murder", vec![O(foe)]);
            settle(&mut g);
            assert_eq!(count(&g, id, "P1P1"), 2)
        }
        "Sokrates, Athenian Teacher" => {
            assert!(has(&g, id, Hexproof));
            assert!(!has(&h, id, Hexproof))
        }
        "Sungold Sentinel" => {
            let z = g.player(A).exile.len() + g.player(B).exile.len();
            attack(&mut g, &[id]);
            assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), z + 1)
        }
        "The Book of Exalted Deeds" => {
            bring(&mut g, db, "Revitalize");
            next(&mut g, Step::End);
            assert_eq!(tokens(&g, "Angel"), 1)
        }
        "The Unluckiest Planeswalker" if p.index == 0 => {
            cast(&mut h, db, "Holy Strength", vec![O(bear)]);
            settle(&mut h);
            assert_eq!(tokens(&h, "Gremlin"), 1)
        }
        "Tocasia, Dig Site Mentor" | "Whip of Erebos" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let kw = if n == "Whip of Erebos" {
                Lifelink
            } else {
                Vigilance
            };
            assert!(has(&g, bear, kw.clone()));
            destroy(&mut g, id);
            assert!(!has(&g, bear, kw))
        }
        "Urtet, Remnant of Memnarch" => {
            bring(&mut g, db, "Universal Automaton");
            assert_eq!(tokens(&g, "Myr"), 1)
        }
        "Gargantuan Gorilla" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                for c in f["players"][0]["battlefield"].as_array_mut().unwrap() {
                    if c == "Forest" {
                        *c = json!("Snow-Covered Forest")
                    }
                }
            });
            until(&mut g, |v| {
                v.active == A && v.step == Step::Upkeep && quiet(v)
            });
            assert!(has(&g, id, Trample))
        }
        "Inniaz, the Gale Force" => {
            let (mut g, c) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Wind Drake");
                plus(f, 0, "battlefield", "Air Elemental")
            });
            let d = field(&g, A, "Wind Drake");
            let e = field(&g, A, "Air Elemental");
            attack(&mut g, &[c, d, e]);
            assert!(g
                .battlefield
                .iter()
                .any(|&o| g.obj(o).owner == B && g.obj(o).controller == A));
        }
        "Kylox's Voltstrider" => {
            let c = g.create_card(A, db.get("Shock").unwrap(), Exile);
            g.track.exiled_with.insert(c, id);
            g.refresh();
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 1, .. }))
                .unwrap_or_else(|| panic!("crew {:?}", g.legal_actions_of_card(A, id).last()));
            go(&mut g, a);
            settle(&mut g);
            assert!(g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
            attack(&mut g, &[id]);
            assert!(g.obj(c).moved_to.is_some());
        }
        "Magnetic Web" => {
            seed(&mut g, bear, "MAGNET", 1);
            seed(&mut g, foe, "MAGNET", 1);
            attack(&mut g, &[bear]);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            if let Decision::DeclareBlockers {
                candidates,
                attackers,
                ..
            } = g.pending()
            {
                assert!(g
                    .required_blocks(&candidates, &attackers)
                    .contains(&(foe, bear)));
            }
        }
        "Sarkhan the Masterless" if p.index == 0 => {
            until(&mut g, |h| {
                h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            go(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, P(A))],
                },
            );
            settle(&mut g);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "Sephiroth, Fallen Hero" => {
            let (mut g, c) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            seed(&mut g, t, "P1P1", 1);
            attack(&mut g, &[c]);
            assert_eq!(pt(&g, t), (8, 6));
        }
        "Urza's Sylex" => {
            assert!(h
                .player(A)
                .hand
                .iter()
                .any(|&c| h.obj(c).card.name == "Jace Beleren"));
        }
        "Koh, the Face Stealer" => {
            assert_eq!(pt(&h, id), (6, 6));
            h = activate(&h, id, 1, None, 0).after;
            assert_eq!(pt(&h, id), (7, 6));
        }
        _ => (),
    }
}
