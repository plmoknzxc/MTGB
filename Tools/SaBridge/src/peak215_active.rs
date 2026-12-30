//! Batch 215. Resolve each activated ability independently, from a legal action.
//! Each entry is a reviewed result after payment. "self" identifies the ability
//! source and "~" marks the opponent's objects. Mana abilities resolve immediately.
//! Delayed triggers and effects record registration; trigger_test exercises selected
//! follow-up events separately. A passing example does not cover every choice.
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
}
#[rustfmt::skip]
fn plan(n:&str)->&'static [Case]{match n{
    "Acidic Dagger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Acidic Dagger"}],
    "Adagia, Windswept Bastion"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("CHARGE",12)],setup:"",target:"",expected:"token Bone Saw|Bone Saw>Battlefield|Bone Saw=Bone Saw [Equip]"}],
    "Adaptive Training Post"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("CHARGE",3)],setup:"",target:"",expected:"command Adaptive Training Post"}],
    "Afterburner Expert"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Afterburner Expert 6/4"}],
    "Ajani Goldmane"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3 [Vigilance]|Universal Automaton=Universal Automaton 2/2 [Changeling,Vigilance]|Memnite=Memnite 2/2 [Vigilance]|Rumbling Baloth=Rumbling Baloth 5/5 [Vigilance]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Avatar Token|Avatar Token>Battlefield|Avatar Token=Avatar Token 40/40"}],
    "Ajani Vengeant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest=Forest [SkipNextUntap]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|life0+3|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Island>Graveyard|~Plains>Graveyard|~Forest>Graveyard"}],
    "Ajani, Adversary of Tyrants"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake P1P1+1|~Memnite P1P1+1|~Wind Drake=Wind Drake 3/3 [Flying]|~Memnite=Memnite 2/2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Ajani, Adversary of Tyrants"}],
    "Ajani, Caller of the Pride"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite=Memnite 2/2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [Flying,DoubleStrike]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|token Cat Token|Cat Token>Battlefield|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2|Cat Token=Cat Token 2/2"}],
    "Ajani, Inspiring Leader"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+2|~Memnite P1P1+2|~Memnite=Memnite 3/3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Exile|life1+2"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Flying,DoubleStrike]|Universal Automaton=Universal Automaton 1/1 [Changeling,Flying,DoubleStrike]|Memnite=Memnite 1/1 [Flying,DoubleStrike]|Rumbling Baloth=Rumbling Baloth 4/4 [Flying,DoubleStrike]|continuous+1"}],
    "Ajani, Mentor of Heroes"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|Rumbling Baloth=Rumbling Baloth 5/5"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal4|Wind Drake>Hand|Forest>Library|Shock>Library|Memnite>Library"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+100"}],
    "Ajani, Valiant Protector"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+2|~Memnite=Memnite 3/3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal2|Wind Drake>Hand|Forest>Library"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+40|~Memnite=Memnite 41/41 [Trample]|continuous+1"}],
    "Ajani, Wise Counselor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+4"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4|Universal Automaton=Universal Automaton 3/3 [Changeling]|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+40|~Memnite=Memnite 41/41"}],
    "Ajani, the Greathearted"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3 [Vigilance]|Universal Automaton=Universal Automaton 2/2 [Changeling,Vigilance]|Memnite=Memnite 2/2 [Vigilance]|Rumbling Baloth=Rumbling Baloth 5/5 [Vigilance]"}],
    "Angrath, Minotaur Pirate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"pirate",target:"",expected:"Universal Automaton>Battlefield|Universal Automaton=Universal Automaton 1/1 [Changeling]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|life1-7"}],
    "Aphelia, Viper Whisperer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Aphelia, Viper Whisperer"}],
    "Arachnus Spinner"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"web",target:"",expected:"Arachnus Web on ~Memnite|Arachnus Web>Battlefield|Arachnus Web=Arachnus Web [Enchant]"}],
    "Arashi, the Sky Asunder"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Wind Drake dmg2|~Wind Drake>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"hand",seed:&[],setup:"",target:"",expected:"~Wind Drake dmg2|~Wind Drake>Graveyard"}],
    "Arcane Lighthouse"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hexproof",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|command Arcane Lighthouse"}],
    "Arcum Dagsson"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite>Graveyard"}],
    "Arena"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Wastes|tap Wastes|tap Wastes|tap self|tap Rumbling Baloth|tap ~Rumbling Baloth"}],
    "Arlinn, Voice of the Pack"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wolf Token P1P1+1|token Wolf Token|Wolf Token>Battlefield|Wolf Token=Wolf Token 3/3"}],
    "Arwen Undómiel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 2/2|Runeclaw Bear P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3"}],
    "Arzakon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Black Lotus|Black Lotus>Battlefield|Black Lotus=Black Lotus"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Library|Forest>Library|Memnite>Library|Shock>Library|~Shock>Library|~Island>Library|~Wind Drake>Library|~Memnite>Library|Walking Corpse>Library|Shock>Library|Island>Library|Bone Saw>Library|Forest>Library|Hill Giant>Library|Memnite>Library|~Runeclaw Bear>Library|~Shock>Library|Island>Hand|Island>Hand|Plains>Hand|Hill Giant>Hand|Wind Drake>Hand|Island>Hand|Island>Hand|~Plains>Hand|~Island>Hand|~Forest>Hand|~Shock>Hand|~Shock>Hand|~Wind Drake>Hand|~Island>Hand"}],
    "Ashiok, Sculptor of Fears"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Graveyard|Shock>Graveyard|~Forest>Graveyard|~Wind Drake>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Runeclaw Bear>Battlefield|~Runeclaw Bear=Runeclaw Bear 2/2"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0"}],
    "Ashnod, Flesh Mechanist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Zombie Token|Zombie Token>Battlefield|entered tapped Zombie Token|Zombie Token=Zombie Token 3/3"}],
    "Asmodeus the Archfiend"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|Forest>Exile"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Hand|life0-1"}],
    "Asmoranomardicadaistinaculdacar"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"food",target:"",expected:"~Memnite dmg6|~Memnite>Graveyard"}],
    "Assault Formation"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"wall",target:"",expected:"command Assault Formation"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"wall",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/3|Universal Automaton=Universal Automaton 1/2 [Changeling]|Memnite=Memnite 1/2|Rumbling Baloth=Rumbling Baloth 4/5|Wall of Wood=Wall of Wood 0/4 [Defender]|continuous+1"}],
    "Atarka Pummeler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Menace]|Universal Automaton=Universal Automaton 1/1 [Changeling,Menace]|Memnite=Memnite 1/1 [Menace]|Rumbling Baloth=Rumbling Baloth 4/4 [Menace]|self=Atarka Pummeler 4/5 [Menace]|continuous+1"}],
    "Atemsis, All-Seeing"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Walking Corpse>Graveyard"}],
    "Avarice Totem"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self controller1|~Exploration controller0"}],
    "Aven Soulgazer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"saw ~Rumbling Baloth"}],
    "Bag of Tricks"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"big",target:"",expected:"roll 8|reveal1|Ulamog's Crusher>Battlefield|Ulamog's Crusher=Ulamog's Crusher 8/8 [Annihilator(2)]"}],
    "Balduvian Hydra"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P0",3)],setup:"",target:"",expected:"self Shield(1)"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self P1P0+1|self=Balduvian Hydra 1/1 [EtbCounter(P1P0, X)]"}],
    "Bandit's Haul"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOOT",3)],setup:"",target:"",expected:"Forest>Hand"}],
    "Banshee"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg1|life0-1|~Memnite>Graveyard"}],
    "Barad-dûr"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"death",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"death",target:"",expected:"token Orc Army Token|Orc Army Token>Battlefield|Orc Army Token P1P1+2|Orc Army Token=Orc Army Token 2/2"}],
    "Barbarian Guides"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Barbarian Guides 1/2 [LandwalkValid]|continuous+1"}],
    "Baru, Wurmspeaker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Wurm Token|Wurm Token>Battlefield|Wurm Token=Wurm Token 6/6 [Trample]"}],
    "Basri, Devoted Paladin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite=Memnite 2/2 [Vigilance]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Basri, Devoted Paladin"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4 [Flying]|Universal Automaton=Universal Automaton 3/3 [Changeling,Flying]|Memnite=Memnite 3/3 [Flying]|Rumbling Baloth=Rumbling Baloth 6/6 [Flying]|continuous+1"}],
    "Belisarius Cawl"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Astartes Warrior Token|Astartes Warrior Token>Battlefield|Astartes Warrior Token=Astartes Warrior Token 2/2 [Vigilance]"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[],setup:"equipment",target:"",expected:"reveal2|Bone Saw>Hand|Forest>Library"}],
    "Biomancer's Familiar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Biomancer's Familiar"}],
    "Blast Zone"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self CHARGE+2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Graveyard|Bone Saw>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard"}],
    "Blood Hustler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|life1-1|life0+1|self=Blood Hustler 2/2"}],
    "Bloodletter Quill"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|life0-1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("BLOOD",3)],setup:"",target:"",expected:"self BLOOD-1"}],
    "Bloodsprout Talisman"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"continuous+1"}],
    "Boldwyr Intimidator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite +Coward|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite +Warrior|continuous+1"}],
    "Bonds of Mortality"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hexproof",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|continuous+4"}],
    "Bonecache Overseer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"left",target:"",expected:"Forest>Hand"}],
    "Bontu the Glorified"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 1/1|life1-1|life0+1"}],
    "Boom Scholar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|Runeclaw Bear=Runeclaw Bear 2/2 [Trample]|Universal Automaton=Universal Automaton 1/1 [Changeling,Trample]|Memnite=Memnite 1/1 [Trample]|Rumbling Baloth=Rumbling Baloth 4/4 [Trample]|self=Boom Scholar 5/5 [Trample]|continuous+1"}],
    "Bottle of Suleiman"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"coin",target:"",expected:"coin true|token Djinn Token|Djinn Token>Battlefield|Djinn Token=Djinn Token 5/5 [Flying]"}],
    "Bound by Moonsilver"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"self on ~Memnite"}],
    "Bounty Board"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite BOUNTY+1"}],
    "Bramblefort Fink"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"oko",target:"",expected:"self=Bramblefort Fink 10/10|continuous+1"}],
    "Brutal Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"peek Forest"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|self=Brutal Deceiver 3/2 [FirstStrike]|continuous+1|peek Forest"}],
    "Brutal Hordechief"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Brutal Hordechief"}],
    "Callous Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"peek Forest"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|self=Callous Deceiver 2/3 [Flying]|continuous+1|peek Forest"}],
    "Calming Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Calming Licid 2/2 [Enchant]|continuous+1"}],
    "Campfire"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0+2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"graveCommander",target:"",expected:"Isamaru, Hound of Konda>Hand|Walking Corpse>Library|Shock>Library|Island>Library|Bone Saw>Library|Forest>Library|Hill Giant>Library|Memnite>Library"}],
    "Campus Crier"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"token Jace Token|Jace Token>Battlefield|Jace Token LOYALTY+2|Jace Token=Jace Token"}],
    "Candles of Leng"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Forest>Graveyard"}],
    "Captain America, First Avenger"=> &[Case { sacrifice:false,mana:false, index:0, x:1,zone:"battlefield",seed:&[],setup:"equip",target:"B",expected:"tap Wastes|tap Wastes|tap Wastes|life1-1|self=Captain America, First Avenger 4/4"}],
    "Captain Benjamin Sisko"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Memnite>Battlefield|life0-2|Shock>Graveyard|Memnite=Memnite 1/1"}],
    "Cellar Door"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"cellar",target:"A",expected:"Memnite>Graveyard|token Zombie Token|Zombie Token>Battlefield|Zombie Token=Zombie Token 2/2"}],
    "Centaur Garden"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|life0-1|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite=Memnite 4/4|continuous+1"}],
    "Cephalid Coliseum"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|life0-1|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Hand|~Wind Drake>Hand|~Shock>Hand|~Shock>Graveyard|~Island>Graveyard|~Wind Drake>Graveyard"}],
    "Chainer, Dementia Master"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Runeclaw Bear>Battlefield|~Runeclaw Bear=Runeclaw Bear 3/3|continuous+1"}],
    "Chandra Nalaar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-1"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-10|~Rumbling Baloth dmg10|~Wind Drake dmg10|~Memnite dmg10|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard"}],
    "Chandra, Flamecaller"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Elemental Token|Elemental Token>Battlefield|token Elemental Token|Elemental Token>Battlefield|Elemental Token=Elemental Token 3/1 [Haste]|Elemental Token=Elemental Token 3/1 [Haste]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand"},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear dmg2|Universal Automaton dmg2|Memnite dmg2|Rumbling Baloth dmg2|~Rumbling Baloth dmg2|~Wind Drake dmg2|~Memnite dmg2|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard"}],
    "Chandra, Flameshaper"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|command Chandra, Flameshaper|pool [0, 0, 0, 3, 0, 0]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Rumbling Baloth|Rumbling Baloth>Battlefield|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear dmg1|Universal Automaton dmg1|Memnite dmg1|Rumbling Baloth dmg1|self LOYALTY-1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|Universal Automaton>Graveyard|Memnite>Graveyard|~Memnite>Graveyard"}],
    "Chandra, Novice Pyromancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 3/1 [Changeling]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 2, 0, 0]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard"}],
    "Chandra, Pyrogenius"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg4|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-6|~Rumbling Baloth dmg6|~Wind Drake dmg6|~Memnite dmg6|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard"}],
    "Chaos Orb"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Wind Drake>Graveyard|self>Graveyard"}],
    "Charm Peddler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Charm Peddler"}],
    "Chromatic Armor"=> &[Case { sacrifice:false,mana:false, index:0, x:1,zone:"hand",seed:&[],setup:"aura",target:"",expected:"self SLEIGHT+1"}],
    "Clive's Hideaway"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Cmdr. Troi, Outgoing Empath"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"opponent",target:"",expected:"copy spell|life0-2|~Shock>Graveyard|life0-2|~Shock>Graveyard"}],
    "Coin of Mastery"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token"}],
    "Commander Mustard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Soldier attack deals 1"}],
    "Commodore Guff"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Wizard Token|Wizard Token>Battlefield|Wizard Token=Wizard Token 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|life1-1"}],
    "Compleated Huntmaster"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Incubator Token P1P1+3|token Incubator Token|Incubator Token>Battlefield|Incubator Token=Incubator Token"}],
    "Constrictor Sage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"tap ~Memnite|~Memnite STUN+1"}],
    "Convulsing Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Convulsing Licid 2/2 [Enchant]|continuous+1"}],
    "Coral Reef"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"blue",target:"",expected:"self POLYP+2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("POLYP",3)],setup:"blue",target:"",expected:"~Memnite P0P1+1|~Memnite=Memnite 1/2"}],
    "Corpse Harvester"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"zombie",target:"",expected:"reveal1|Walking Corpse>Hand|reveal1|Swamp>Hand"}],
    "Corrupting Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Corrupting Licid 2/2 [Enchant]|~Memnite=Memnite 1/1 [Fear]|continuous+1"}],
    "Cromat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"block",target:"",expected:"~Rumbling Baloth>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Cromat 5/5 [Flying]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"regen self"},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Cromat 6/6|continuous+1"},Case { sacrifice:false,mana:false, index:4, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self>Library"}],
    "Crown of Convergence"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"anthem",target:"",expected:"reveal1|Runeclaw Bear>Library|Runeclaw Bear=Runeclaw Bear 2/2|Rumbling Baloth=Rumbling Baloth 4/4"}],
    "Cruel Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"peek Forest"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|continuous+1|peek Forest"}],
    "Cryptic Coat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self>Hand"}],
    "Cursed Recording"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"delayed+1"}],
    "Daghatar the Adamant"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"fresh",seed:&[],setup:"move",target:"",expected:"~Memnite P1P1-1|self P1P1+1|~Memnite=Memnite 2/2|self=Daghatar the Adamant 4/4 [Vigilance,EtbCounter(P1P1, Fixed(4))]"}],
    "Dark Apostle"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Dark Apostle"}],
    "Dark Depths"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"depths",target:"",expected:"self ICE-1"}],
    "Dark Maze"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Dark Maze|delayed+1"}],
    "Dark Sphere"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Dark Sphere"}],
    "Dauthi Voidwalker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"void",target:"",expected:"cast from opponent exile"}],
    "Dawnhand Dissident"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|surveil 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile"}],
    "Daxos the Returned"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"experience",target:"",expected:"token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 3/3"}],
    "Deadlock Trap"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"energy",target:"",expected:"tap ~Memnite|command Deadlock Trap"}],
    "Deadly Designs"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self PLOT+1"}],
    "Death Kiss"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Death Kiss 7/7|~Rumbling Baloth Goaded(PlayerId(0))|~Wind Drake Goaded(PlayerId(0))"}],
    "Deathless Pilot"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"self>Hand"}],
    "Demolition Field"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"nonbasic",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"nonbasic",target:"",expected:"~Azorius Guildgate>Graveyard|~Island>Battlefield|Island>Battlefield|~Island=Island|Island=Island"}],
    "Den of the Bugbear"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Den of the Bugbear 3/2|continuous+1"}],
    "Departed Deckhand"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Departed Deckhand"}],
    "Dermotaxi"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"self=Walking Corpse 2/2"}],
    "Dimir Doppelganger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Runeclaw Bear>Exile|self=Runeclaw Bear 2/2"}],
    "Diviner's Lockbox"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|self>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand"}],
    "Divining Witch"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|Shock>Exile|Memnite>Exile|Plains>Exile|Island>Exile|reveal1|Forest>Hand"}],
    "Dominating Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|~Memnite controller0|self=Dominating Licid 1/1 [Enchant]|continuous+1"}],
    "Donald Blake, Guise of Thor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self FLYING+1|self +Warrior|self=Donald Blake, Guise of Thor 3/5 [Lifelink,Flying]|continuous+1"}],
    "Dracoplasm"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"fresh",seed:&[],setup:"move",target:"",expected:"self=Dracoplasm 4/3 [Flying]|continuous+1"}],
    "Dragonkin Berserker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"token Dragon Token|Dragon Token>Battlefield|Dragon Token=Dragon Token 5/5 [Flying]"}],
    "Drivnod, Carnage Dominus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self INDESTRUCTIBLE+1|self=Drivnod, Carnage Dominus 8/3 [Indestructible]"}],
    "Dulcet Sirens"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Dulcet Sirens"}],
    "Dwarven Sea Clan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"delayed+1"}],
    "Dyfed, the Guiding Hand"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Powerstone Token|Powerstone Token>Battlefield|token Powerstone Token|Powerstone Token>Battlefield|entered tapped Powerstone Token|Powerstone Token=Powerstone Token|entered tapped Powerstone Token|Powerstone Token=Powerstone Token"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Memnite|untap ~Bone Saw"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Earthen Ally"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Wastes P1P1+5|Wastes=Wastes 5/5 [Haste]|continuous+1"}],
    "Ebony Fly"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 2|self=Ebony Fly 2/2 [Flying]|continuous+1"}],
    "Echoing Cavern"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"dragon",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"dragon",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"dragon",target:"",expected:"Shivan Dragon>Hand"}],
    "Eladamri, Korvecdal"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Eldest Dragon Highlander"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 8/8 [Changeling]|self=Eldest Dragon Highlander 14/14 [Flying,Trample,Rampage(2)]|continuous+1"}],
    "Ellie and Alan, Paleontologists"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Elspeth Tirel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+4"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Soldier Token|Soldier Token>Battlefield|token Soldier Token|Soldier Token>Battlefield|token Soldier Token|Soldier Token>Battlefield|Soldier Token=Soldier Token 1/1|Soldier Token=Soldier Token 1/1|Soldier Token=Soldier Token 1/1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard"}],
    "Elspeth, Undaunted Hero"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake P1P1+1|~Memnite P1P1+1|~Wind Drake=Wind Drake 3/3 [Flying]|~Memnite=Memnite 2/2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"hoplite",target:"",expected:"Sunlit Hoplite>Battlefield|Sunlit Hoplite=Sunlit Hoplite 3/1 [FirstStrike]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 5/5 [Flying]|Universal Automaton=Universal Automaton 4/4 [Changeling,Flying]|Memnite=Memnite 4/4 [Flying]|Rumbling Baloth=Rumbling Baloth 7/7 [Flying]|continuous+1"}],
    "Elvish Scout"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"untap Runeclaw Bear|command Elvish Scout"}],
    "Emissary of Grudges"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"foeShock",target:"",expected:"life1-2|~Shock>Graveyard"}],
    "Enraging Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Enraging Licid 1/1 [Enchant]|~Memnite=Memnite 1/1 [Haste]|continuous+1"}],
    "Eradicator Valkyrie"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"~Rumbling Baloth>Graveyard"}],
    "Erebos's Emissary"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Erebos's Emissary 5/5|continuous+1"}],
    "Everflame Eidolon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Everflame Eidolon 2/1|continuous+1"}],
    "Evolution Vat"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap ~Memnite|~Memnite P1P1+1|~Memnite=Memnite 2/2|continuous+1"}],
    "Evra, Halcyon Witness"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0-36|self=Evra, Halcyon Witness 40/4 [Lifelink]|continuous+1"}],
    "Ezrim, Agency Chief"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Ezrim, Agency Chief 5/5 [Flying,Vigilance]|continuous+1"}],
    "Faldorn, Dread Wolf Herald"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|command Faldorn, Dread Wolf Herald"}],
    "Fall of Cair Andros"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg7|~Memnite>Graveyard|token Orc Army Token|Orc Army Token>Battlefield|Orc Army Token P1P1+6|Orc Army Token=Orc Army Token 6/6"}],
    "False Floor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear>Exile|Universal Automaton>Exile|Memnite>Exile|Rumbling Baloth>Exile|~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile"}],
    "Feral Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"peek Forest"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|self=Feral Deceiver 5/4 [Trample]|continuous+1|peek Forest"}],
    "Forcefield"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Forcefield"}],
    "Freyalise, Llanowar's Fury"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Elf Druid Token|Elf Druid Token>Battlefield|Elf Druid Token=Elf Druid Token 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand"}],
    "Furnace Brood"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Furnace Brood"}],
    "Furnace Gremlin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Furnace Gremlin 2/2|continuous+1"}],
    "Fylgja"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[("HEALING",3)],setup:"aura",target:"",expected:"Runeclaw Bear Shield(1)"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"self HEALING+1"}],
    "Garruk Wildspeaker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Plains|untap ~Forest"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"token Beast Token|Beast Token>Battlefield|Beast Token=Beast Token 3/3"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"Runeclaw Bear=Runeclaw Bear 5/5 [Trample]|Universal Automaton=Universal Automaton 4/4 [Changeling,Trample]|Memnite=Memnite 4/4 [Trample]|Rumbling Baloth=Rumbling Baloth 7/7 [Trample]|continuous+1"}],
    "Garth One-Eye"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Black Lotus>Battlefield|Black Lotus=Black Lotus"}],
    "Gem Bazaar"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"chosen",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]"}],
    "Gemstone Caverns"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[("LUCK",1)],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Genesis Device"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Forest>Graveyard|Island>Graveyard|Swamp>Graveyard|Plains>Graveyard|Mountain>Graveyard|Wastes>Graveyard|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|entered tapped Island|Island=Island|entered tapped Plains|Plains=Plains|entered tapped Forest|Forest=Forest|entered tapped Island|Island=Island|entered tapped Plains|Plains=Plains|entered tapped Forest|Forest=Forest|entered tapped Island|Island=Island|entered tapped Plains|Plains=Plains|entered tapped Forest|Forest=Forest|entered tapped Island|Island=Island|entered tapped Plains|Plains=Plains|entered tapped Forest|Forest=Forest"}],
    "Genju of the Fields"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"Plains=Plains 2/5|continuous+1"}],
    "Ghost-Lit Stalker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Graveyard|~Island>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"~Shock>Graveyard|~Island>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard"}],
    "Gideon Blackblade"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Rumbling Baloth=Rumbling Baloth 4/4 [Vigilance]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Exile"}],
    "Gideon Jura"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Gideon Jura"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapfoe",target:"",expected:"~Rumbling Baloth>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self=Gideon Jura 6/6|command Gideon Jura|continuous+1"}],
    "Gideon, Champion of Justice"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY+3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self=Gideon, Champion of Justice 16/16 [Indestructible]|command Gideon, Champion of Justice|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Exile|Universal Automaton>Exile|Memnite>Exile|Rumbling Baloth>Exile|Bone Saw>Exile|Forest>Exile|Island>Exile|Swamp>Exile|Plains>Exile|Mountain>Exile|Wastes>Exile|Forest>Exile|Island>Exile|Swamp>Exile|Plains>Exile|Mountain>Exile|Wastes>Exile|Forest>Exile|Island>Exile|Swamp>Exile|Plains>Exile|Mountain>Exile|Wastes>Exile|~Rumbling Baloth>Exile|~Wind Drake>Exile|~Memnite>Exile|~Bone Saw>Exile|~Exploration>Exile|~Island>Exile|~Plains>Exile|~Forest>Exile"}],
    "Gilt-Leaf Alchemist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Forest>Battlefield|Forest=Forest"}],
    "Glass-Cast Heart"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Vampire Token|Vampire Token>Battlefield|Vampire Token=Vampire Token 1/1 [Lifelink]"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"blood",target:"",expected:"life1-13|life0+13"}],
    "Gliding Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Gliding Licid 2/2 [Enchant]|~Memnite=Memnite 1/1 [Flying]|continuous+1"}],
    "Glittering Lynx"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Glittering Lynx"}],
    "Glittering Stockpile"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self STASH+1|pool [0, 0, 0, 1, 0, 0]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[("STASH",3)],setup:"",target:"",expected:"tap self|self>Graveyard|pool [0, 0, 0, 0, 3, 0]"}],
    "Goblin Artisans"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"memnite",target:"",expected:"coin false|countered|Memnite>Graveyard"}],
    "Goblin Bangchuckers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"coin false|self dmg2|self>Graveyard"}],
    "Goblin Goliath"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Goblin Goliath"}],
    "Gogo, Master of Mimicry"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"ability",target:"",expected:"copy ability|copy ability|Forest>Hand|Wind Drake>Hand|Shock>Hand"}],
    "Gonti's Machinations"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"energy",target:"",expected:"life1-3|life0+3"}],
    "Great Fang Chroniclers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Muraganda Petroglyphs>Battlefield|Runeclaw Bear=Runeclaw Bear 4/4|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6|~Rumbling Baloth=Rumbling Baloth 6/6|~Memnite=Memnite 3/3|Muraganda Petroglyphs=Muraganda Petroglyphs|continuous+1"}],
    "Great Hall of the Biblioplex"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|life0-1|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Great Hall of the Biblioplex 2/4|continuous+1"}],
    "Gremlin Mine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg4|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"charge",target:"Bone Saw",expected:"Bone Saw CHARGE-4"}],
    "Grenzo, Dungeon Warden"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Island>Graveyard"}],
    "Grim Giganotosaurus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+10|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|self=Grim Giganotosaurus 20/20"}],
    "Grimgrin, Corpse-Born"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapself",target:"",expected:"untap self|self P1P1+1|self=Grimgrin, Corpse-Born 6/6"}],
    "Ground Pounder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"highRoll",target:"",expected:"roll 6|self=Ground Pounder 8/8 [Trample]|continuous+2"}],
    "Gwafa Hazid, Profiteer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite BRIBERY+1|~Forest>Hand"}],
    "Gwyndala, the Progeny"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"equipToken",target:"Bone Saw",expected:"Bonesplitter=Bone Saw [Equip]"}],
    "Hakim, Loreweaver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"holy",target:"",expected:"Holy Strength on self|Holy Strength>Battlefield|self=Hakim, Loreweaver 3/6 [Flying]|Holy Strength=Holy Strength [Enchant]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"holy",target:"",expected:"Holy Strength>Graveyard|self=Hakim, Loreweaver 2/4 [Flying]"}],
    "Halo Fountain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"fountain",target:"",expected:"token Citizen Token|Citizen Token>Battlefield|Citizen Token=Citizen Token 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"fountain",target:"",expected:"Forest>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"fountain",target:"",expected:"winner [PlayerId(0)]"}],
    "Hardbristle Bandit"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Healer's Headdress"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on Rumbling Baloth|Rumbling Baloth=Rumbling Baloth 4/6"}],
    "Heart Wolf"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Universal Automaton=Universal Automaton 3/1 [Changeling,FirstStrike]|delayed+1|continuous+1"}],
    "Hearthhull, the Worldseed"=> &[Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("CHARGE",8)],setup:"",target:"",expected:"life1-2|Forest>Hand|Wind Drake>Hand|command Hearthhull, the Worldseed"}],
    "Hei Bai, Forest Guardian"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"legendary",target:"",expected:"token Spirit Token|Spirit Token>Battlefield|Spirit Token=Spirit Token 1/1"}],
    "Helix Pinnacle"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self TOWER+2"}],
    "Herald of Hadar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"highRoll",target:"",expected:"roll 20|life1-2|life0+2|token Treasure Token|Treasure Token>Battlefield|token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token|Treasure Token=Treasure Token"}],
    "Heroes' Podium"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"hero",target:"",expected:"reveal1|Isamaru, Hound of Konda>Hand|Forest>Library"}],
    "Hexhaven Dueling Arena"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"prepare",target:"Student",expected:"Student prepared true"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"prepare",target:"Student",expected:"Student prepared true"}],
    "Hickory Woodlot"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DEPLETION",3)],setup:"",target:"",expected:"tap self|self DEPLETION-1|pool [0, 0, 0, 0, 2, 0]"}],
    "Hidden Cataract"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Hidden Courtyard"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Hidden Necropolis"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Hidden Nursery"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Hidden Volcano"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Hightide Hermit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"energy",target:"",expected:"command Hightide Hermit"}],
    "Higure, the Still Wind"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Higure, the Still Wind"}],
    "Hithlain Rope"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Island>Battlefield|self controller1|entered tapped Island|Island=Island"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|self controller1"}],
    "Hive of the Eye Tyrant"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Hive of the Eye Tyrant 3/3 [Menace]|continuous+1"}],
    "Homeward Path"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"control",target:"",expected:"Runeclaw Bear controller0"}],
    "Hope of Ghirapur"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"command Hope of Ghirapur"}],
    "Howlsquad Heavy"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"speed",target:"",expected:"tap self|pool [0, 0, 0, 3, 0, 0]"}],
    "Howltooth Hollow"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Huatli, Dinosaur Knight"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton P1P1+2|Universal Automaton=Universal Automaton 3/3 [Changeling]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 5/5 [Changeling]|continuous+1"}],
    "Huatli, Radiant Champion"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY+4"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 5/5|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Huatli, Radiant Champion"}],
    "Huatli, Warrior Poet"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+4"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Dinosaur Token|Dinosaur Token>Battlefield|Dinosaur Token=Dinosaur Token 3/3 [Trample]"},Case { sacrifice:false,mana:false, index:2, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake dmg1|~Memnite dmg1|~Memnite>Graveyard|command Huatli, Warrior Poet"}],
    "Icebreaker Kraken"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snow",target:"",expected:"self>Hand"}],
    "Identity Echo"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth>Exile|reveal2|Wind Drake>Battlefield|Forest>Library|Wind Drake=Wind Drake 2/2 [Flying]"}],
    "Immortal Coil"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Impossible Man"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"self=Impossible Man 2/2"}],
    "Infinite Hourglass"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"self TIME-1|Runeclaw Bear=Runeclaw Bear 2/2|Universal Automaton=Universal Automaton 1/1 [Changeling]|Memnite=Memnite 1/1|Rumbling Baloth=Rumbling Baloth 4/4|~Rumbling Baloth=Rumbling Baloth 4/4|~Wind Drake=Wind Drake 2/2 [Flying]|~Memnite=Memnite 1/1"}],
    "Intrepid Paleontologist"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile"}],
    "Iron Man Armor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Iron Man Armor 4/4 [Equip,Flying]|continuous+1"}],
    "Ith, High Arcanist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"untap Runeclaw Bear|command Ith, High Arcanist"}],
    "Ivy Seer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"green",target:"Runeclaw Bear",expected:"Runeclaw Bear=Runeclaw Bear 3/3|continuous+1"}],
    "Ixidor, Reality Sculptor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"face up Runeclaw Bear|Runeclaw Bear=Runeclaw Bear 2/2"}],
    "Izzet Guildmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"copy spell|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"sorcery",target:"",expected:"copy spell|life0-3|Lava Spike>Graveyard|life1-3|Lava Spike>Graveyard"}],
    "Jace, Unraveler of Secrets"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1|Wind Drake>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Jace, Unraveler of Secrets"}],
    "Jace, the Mind Sculptor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal1|~Forest>Library"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Walking Corpse>Library|Forest>Library"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Hand"},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Island>Exile|~Plains>Exile|~Memnite>Exile|~Shock>Exile|~Wind Drake>Exile|~Forest>Exile|~Shock>Library|~Island>Library|~Wind Drake>Library|~Memnite>Library"}],
    "Jaya Ballard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 3, 0, 0]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Jaya Ballard"}],
    "Jeong Jeong, the Deserter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|self=Jeong Jeong, the Deserter 3/4 [Firebending(Fixed(1))]|command Jeong Jeong, the Deserter"}],
    "Jester's Scepter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"castExile",target:"",expected:"countered|Shock>Graveyard"}],
    "Jeweled Spirit"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Jeweled Spirit 3/3 [Flying,ProtectionFrom]|continuous+1"}],
    "Jiang Yanggu"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 3/3|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Mowu|Mowu>Battlefield|Mowu=Mowu 3/3"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 19/19 [Trample]|continuous+1"}],
    "Jinxed Choker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self CHARGE+1"}],
    "Jiwari, the Earth Aflame"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"hand",seed:&[],setup:"",target:"",expected:"Runeclaw Bear dmg2|Universal Automaton dmg2|Memnite dmg2|Rumbling Baloth dmg2|~Rumbling Baloth dmg2|~Memnite dmg2|Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|~Memnite>Graveyard"}],
    "Jolrael, Empress of Beasts"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Island=Island 3/3|~Plains=Plains 3/3|~Forest=Forest 3/3|continuous+1"}],
    "Kaho, Minamo Historian"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Kami of Bamboo Groves"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"conjure",target:"",expected:"new hand Forest|new hand Forest"}],
    "Karn's Sylex"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Bone Saw>Graveyard|~Memnite>Graveyard|~Bone Saw>Graveyard|~Exploration>Graveyard"}],
    "Katsumasa, the Animator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Bone Saw=Bone Saw 1/1 [Equip,Flying]|continuous+2"}],
    "Kaust, Eyes of the Glade"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"face up Runeclaw Bear"}],
    "Kaya, Orzhov Usurper"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Runeclaw Bear>Exile|~Shock>Exile|life0+2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Exile"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"foeExile",target:"",expected:"life1-1|life0+1"}],
    "Kaza, Roil Chaser"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Kaza, Roil Chaser"}],
    "Kefnet the Mindful"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Forest>Hand"}],
    "Kickoff Celebrations"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"speed",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Goblin Piker=Goblin Piker 2/1 [Haste]|continuous+1"}],
    "Kinnan, Bonder Prodigy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Wind Drake>Battlefield|Memnite>Library|Shock>Library|Forest>Library|Plains>Library|Wind Drake=Wind Drake 2/2 [Flying]"}],
    "Kirol, Attentive First-Year"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"trigger",target:"",expected:"copy ability|Forest>Hand|Wind Drake>Hand"}],
    "Kitsune Palliator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear Shield(1)|Universal Automaton Shield(1)|Memnite Shield(1)|Rumbling Baloth Shield(1)|self Shield(1)|~Rumbling Baloth Shield(1)|~Wind Drake Shield(1)|~Memnite Shield(1)|player0 Shield(1)|player1 Shield(1)"}],
    "Kjeldoran Guard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"~Memnite=Memnite 2/2|delayed+1|continuous+1"}],
    "Kjeldoran Outpost"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Soldier Token|Soldier Token>Battlefield|Soldier Token=Soldier Token 1/1"}],
    "Kjeldoran Royal Guard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Kjeldoran Royal Guard"}],
    "Knowledge Vault"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"self>Graveyard|Walking Corpse>Graveyard|Forest>Graveyard|Memnite>Graveyard|Shock>Graveyard|Walking Corpse>Hand"}],
    "Koth, Fire of Resistance"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"mountain",target:"",expected:"reveal1|Mountain>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"mountain",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"mountain",target:"",expected:"command Emblem — Koth, Fire of Resistance"}],
    "Kozilek, the Great Distortion"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"countered|Shock>Graveyard"}],
    "Krotiq Nestguard"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Krotiq Nestguard"}],
    "Krumar Initiate"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Krumar Initiate 4/4"}],
    "Kukemssa Serpent"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest +Island|continuous+1"}],
    "Kumena, Tyrant of Orazca"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"command Kumena, Tyrant of Orazca"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"Forest>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"Universal Automaton P1P1+1|self P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Kumena, Tyrant of Orazca 3/5|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]|Universal Automaton=Universal Automaton 2/2 [Changeling]"}],
    "Labyrinth Raptor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Labyrinth Raptor 3/2 [Menace]|continuous+1"}],
    "Lady Octopus, Inspired Inventor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Lagomos, Hand of Hatred"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"death",target:"",expected:"Island>Hand"}],
    "Lake of the Dead"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:true,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|Swamp>Graveyard|pool [0, 0, 4, 0, 0, 0]"}],
    "Lapis Orb of Dragonkind"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"}],
    "Lavabrink Floodgates"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 2, 0, 0]"}],
    "Lazotep Quarry"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:true,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|Runeclaw Bear>Graveyard|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Exile|token Walking Corpse|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 4/4"}],
    "Leech Bonder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"move",target:"",expected:"~Wind Drake P1P1-1|~Memnite P1P1+1|~Wind Drake=Wind Drake 3/3 [Flying]|~Memnite=Memnite 4/4"}],
    "Leeching Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Leeching Licid 1/1 [Enchant]|continuous+1"}],
    "Liara of the Flaming Fist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth=Rumbling Baloth 4/4 [FirstStrike,DoubleTeam]|continuous+1"}],
    "Liliana, Death Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|life1-2"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2"}],
    "Liliana, Waker of the Dead"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|~Shock>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Liliana, Waker of the Dead"}],
    "Liliana, the Necromancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-2"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake>Graveyard|~Memnite>Graveyard|Walking Corpse>Battlefield|Hill Giant>Battlefield|Walking Corpse=Walking Corpse 2/2|Hill Giant=Hill Giant 3/3"}],
    "Lilypad Village"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"bird",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"bird",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"bird",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|surveil 2/2"}],
    "Lineprancers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ptSticker",target:"",expected:"required block"}],
    "Lithoform Engine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ability",target:"",expected:"copy ability|Forest>Hand|Wind Drake>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"copy spell|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"memnite",target:"",expected:"copy spell|Memnite>Battlefield|Memnite>Battlefield|Memnite=Memnite 1/1|Memnite=Memnite 1/1"}],
    "Littjara Mirrorlake"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth P1P1+1|token Rumbling Baloth|Rumbling Baloth>Battlefield|Rumbling Baloth=Rumbling Baloth 5/5"}],
    "Lochmere Serpent"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Lochmere Serpent"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0+1|Forest>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"graveyard",seed:&[],setup:"foeGrave",target:"",expected:"~Runeclaw Bear>Exile|~Shock>Exile|~Forest>Exile|~Forest>Exile|~Forest>Exile|self>Hand"}],
    "Long-Range Sensor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("CHARGE",3)],setup:"",target:"",expected:"Forest>Exile|Wind Drake>Exile|reveal2|Forest>Library|Wind Drake>Hand"}],
    "Loot, the Pathfinder"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Forest|tap self|pool [0, 0, 0, 0, 3, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"}],
    "Lord Windgrace"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Island>Battlefield|Forest>Battlefield|Island=Island|Forest=Forest"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|Universal Automaton>Graveyard|Memnite>Graveyard|Rumbling Baloth>Graveyard|Bone Saw>Graveyard|~Exploration>Graveyard|token Cat Warrior Token|Cat Warrior Token>Battlefield|token Cat Warrior Token|Cat Warrior Token>Battlefield|token Cat Warrior Token|Cat Warrior Token>Battlefield|token Cat Warrior Token|Cat Warrior Token>Battlefield|token Cat Warrior Token|Cat Warrior Token>Battlefield|token Cat Warrior Token|Cat Warrior Token>Battlefield|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]|Cat Warrior Token=Cat Warrior Token 2/2 [Landwalk(\"Forest]"}],
    "Lost Isle Calling"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("VERSE",3)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand"}],
    "Lotus Vale"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 3, 0]"}],
    "Lukka, Bound to Ruin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 0, 1, 1, 0]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Phyrexian Beast Token|Phyrexian Beast Token>Battlefield|Phyrexian Beast Token=Phyrexian Beast Token 3/3 [Toxic(1)]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"self LOYALTY-1|self dmg1|~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|~Memnite>Graveyard"}],
    "Lullmage Mentor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"merfolk",target:"",expected:"countered|Shock>Graveyard|token Merfolk Token|Merfolk Token>Battlefield|Merfolk Token=Merfolk Token 1/1"}],
    "Lumbering Laundry"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"saw ~Rumbling Baloth"}],
    "Lunar Convocation"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Lwaxana Troi, Charming Guest"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Lwaxana Troi, Charming Guest"}],
    "Lyra, Tolarian Archangel"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Lyra, Tolarian Archangel"}],
    "Maeve, Insidious Singer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Maeve, Insidious Singer|~Memnite Goaded(PlayerId(0))"}],
    "Magda, Brazen Outlaw"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"treasure",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Magda, the Hoardmaster"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"treasure",target:"",expected:"token Scorpion Dragon Token|Scorpion Dragon Token>Battlefield|Scorpion Dragon Token=Scorpion Dragon Token 4/4 [Flying,Haste]"}],
    "Magus of the Scroll"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"forest",target:"",expected:"reveal1|~Memnite dmg2|~Memnite>Graveyard"}],
    "Magus of the Unseen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Bone Saw controller0|~Bone Saw=Bone Saw [Equip,Haste]|delayed+1|continuous+1"}],
    "Marath, Will of the Wild"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"hand",seed:&[],setup:"cast",target:"Runeclaw Bear",expected:"Runeclaw Bear dmg2|Runeclaw Bear>Graveyard"}],
    "Marjhan"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"upkeep",target:"",expected:"untap self"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear dmg1|self=Marjhan 7/8|continuous+1"}],
    "Masked Bandits"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"Forest",expected:"command Masked Bandits"}],
    "Mavinda, Students' Advocate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mavinda, Students' Advocate"}],
    "Maze of Shadows"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"untap Dauthi Slayer|command Maze of Shadows"}],
    "Maze's End"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"gate",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"gate",target:"",expected:"Azorius Guildgate>Battlefield|entered tapped Azorius Guildgate|Azorius Guildgate=Azorius Guildgate"}],
    "Mazemind Tome"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Mechtitan Core"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"artifacts",target:"",expected:"token Mechtitan|Mechtitan>Battlefield|Mechtitan=Mechtitan 10/10 [Flying,Vigilance,Trample,Lifelink,Haste]|delayed+1"}],
    "Mercenaries"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mercenaries"}],
    "Midnight Snack"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"life",target:"",expected:"life1-3"}],
    "Migloz, Maze Crusher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("OIL",3)],setup:"",target:"",expected:"self=Migloz, Maze Crusher 4/4 [EtbCounter(OIL, Fixed(5)),Vigilance,Menace]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("OIL",3)],setup:"",target:"",expected:"self=Migloz, Maze Crusher 6/6 [EtbCounter(OIL, Fixed(5))]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("OIL",3)],setup:"",target:"",expected:"~Exploration>Graveyard"}],
    "Minas Tirith"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Forest>Hand"}],
    "Mindspring Merfolk"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Universal Automaton P1P1+1|self P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]|self=Mindspring Merfolk 2/2"}],
    "Mine Worker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0+1"}],
    "Mirror Wall"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Mirror Wall"}],
    "Mirror-Mad Phantasm"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self>Library|reveal6|Mirror-Mad Phantasm>Battlefield|Wind Drake>Graveyard|Island>Graveyard|Wind Drake>Graveyard|Memnite>Graveyard|Wind Drake>Graveyard|Mirror-Mad Phantasm=Mirror-Mad Phantasm 5/1 [Flying]"}],
    "Mischievous Quanar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"face down self|self= 2/2"}],
    "Mobile Fort"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Mobile Fort 3/5 [Defender]|command Mobile Fort|continuous+1"}],
    "Moonring Island"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"blue",target:"",expected:"peek ~Forest"}],
    "Moratorium Stone"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Exile|Shock>Exile"}],
    "Mosswort Bridge"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Mount Doom"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|life0-1|pool [0, 0, 0, 1, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-1"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"legendary",target:"",expected:"Memnite>Graveyard|Rumbling Baloth>Graveyard|~Rumbling Baloth>Graveyard|~Wind Drake>Graveyard|~Memnite>Graveyard"}],
    "Mouser Foundry"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Robot Token|Robot Token>Battlefield|~Memnite dmg3|~Memnite>Graveyard|Robot Token=Robot Token 1/1"}],
    "Moxite Refinery"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Memnite P1P1-1|Memnite P1P1-1|~Memnite P1P1+2|Memnite=Memnite 1/1|~Memnite=Memnite 5/5"}],
    "Mu Yanling"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Mu Yanling"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"tap ~Rumbling Baloth|tap ~Wind Drake|tap ~Memnite"}],
    "Myriad Landscape"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Island>Battlefield|Island>Battlefield|entered tapped Island|Island=Island|entered tapped Island|Island=Island"}],
    "Naga Fleshcrafter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Rumbling Baloth P1P1+1|Runeclaw Bear=Rumbling Baloth 4/4|Universal Automaton=Rumbling Baloth 4/4|Memnite=Rumbling Baloth 4/4|Rumbling Baloth=Rumbling Baloth 5/5"}],
    "Nahiri, Heir of the Ancients"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Kor Warrior Token|Kor Warrior Token>Battlefield|Bone Saw on Kor Warrior Token|Kor Warrior Token=Kor Warrior Token 2/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"equipment",target:"",expected:"reveal1|Bone Saw>Hand|Shock>Library|Memnite>Library|Wind Drake>Library|Plains>Library|Forest>Library"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|~Memnite>Graveyard"}],
    "Nahiri, the Lithomancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Kor Soldier Token|Kor Soldier Token>Battlefield|Bone Saw on Kor Soldier Token|Kor Soldier Token=Kor Soldier Token 2/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Bone Saw>Battlefield|Bone Saw=Bone Saw [Equip]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Stoneforged Blade|Stoneforged Blade>Battlefield|Stoneforged Blade=Stoneforged Blade [Indestructible,Equip]"}],
    "Necropotence"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|delayed+1"}],
    "Nettling Host"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"conjure",target:"",expected:"new hand Nettlecyst"}],
    "Nettling Imp"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"opponent",target:"",expected:"command Nettling Imp"}],
    "Nicol Bolas, the Deceiver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|Forest>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-7|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand"}],
    "Night Dealings"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[("THEFT",3)],setup:"corpse",target:"",expected:"reveal1|Walking Corpse>Hand"}],
    "Niko, Light of Hope"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth>Exile|delayed+1"}],
    "Nissa, Nature's Artisan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal2|Forest>Battlefield|Wind Drake>Hand|Forest=Forest"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 7/7 [Trample]|Universal Automaton=Universal Automaton 6/6 [Changeling,Trample]|Memnite=Memnite 6/6 [Trample]|Rumbling Baloth=Rumbling Baloth 9/9 [Trample]|continuous+1"}],
    "Nissa, Vital Force"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap Wastes|Wastes=Wastes 5/5 [Haste]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Memnite>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Nissa, Vital Force"}],
    "Nissa, Voice of Zendikar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Plant Token|Plant Token>Battlefield|Plant Token=Plant Token 0/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|Runeclaw Bear=Runeclaw Bear 3/3|Universal Automaton=Universal Automaton 2/2 [Changeling]|Memnite=Memnite 2/2|Rumbling Baloth=Rumbling Baloth 5/5"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+18|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand"}],
    "Nissa, Worldwaker"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Wastes=Wastes 4/4 [Trample]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap Forest|untap Forest|untap Forest|untap ~Forest"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island>Battlefield|Plains>Battlefield|Forest>Battlefield|Island=Island 4/4 [Trample]|Plains=Plains 4/4 [Trample]|Forest=Forest 4/4 [Trample]|Island=Island 4/4 [Trample]|Plains=Plains 4/4 [Trample]|Forest=Forest 4/4 [Trample]|Island=Island 4/4 [Trample]|Plains=Plains 4/4 [Trample]|Forest=Forest 4/4 [Trample]|Island=Island 4/4 [Trample]|Plains=Plains 4/4 [Trample]|Forest=Forest 4/4 [Trample]|continuous+1"}],
    "Noble's Purse"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("COIN",3)],setup:"",target:"",expected:"token Treasure Token|Treasure Token>Battlefield|Treasure Token=Treasure Token"}],
    "Nomad Decoy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap ~Memnite"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap ~Wind Drake|tap ~Memnite"}],
    "Norin and Feldon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Memnite|Memnite>Battlefield|Memnite=Memnite 1/1 [Haste]"}],
    "Norritt"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"~Wind Drake",expected:"untap ~Wind Drake"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"command Norritt"}],
    "Noxious Bayou"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|player0 POISON+1|pool [0, 0, 0, 0, 1, 0]"}],
    "Nullhide Ferox"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Nullhide Ferox 6/6|continuous+1"}],
    "Nurturing Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Nurturing Licid 1/1 [Enchant]|continuous+1"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"licid",target:"",expected:"regen Runeclaw Bear"}],
    "Nylea, Keen-Eyed"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"reveal1|Forest>Graveyard"}],
    "Oath of Lim-Dûl"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Obeka, Brute Chronologist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"step 1 Upkeep"}],
    "Obscuring Aether"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"face down self|self= 2/2"}],
    "Oko, Thief of Crowns"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Food Token|Food Token>Battlefield|Food Token=Food Token"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Bone Saw=Bone Saw 3/3|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Bone Saw controller1|~Memnite controller0"}],
    "Old Man of the Sea"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite controller0"}],
    "Olivia Voldaren"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg1|self P1P1+1|~Memnite>Graveyard|self=Olivia Voldaren 4/4 [Flying]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"vampire",target:"~Universal Automaton",expected:"~Universal Automaton controller0"}],
    "Ominous Lockbox"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Oona, Queen of the Fae"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"white",target:"",expected:"~Savannah Lions>Exile|~Forest>Exile|token Faerie Rogue Token|Faerie Rogue Token>Battlefield|Faerie Rogue Token=Faerie Rogue Token 1/1 [Flying]"}],
    "Oracle's Vault"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|self BRICK+1|command Oracle's Vault"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("BRICK",3)],setup:"",target:"",expected:"Forest>Exile|command Oracle's Vault"}],
    "Ormos, Archive Keeper"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand"}],
    "Orthion, Hero of Lavabrink"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Rumbling Baloth|Rumbling Baloth>Battlefield|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Rumbling Baloth|Rumbling Baloth>Battlefield|token Rumbling Baloth|Rumbling Baloth>Battlefield|token Rumbling Baloth|Rumbling Baloth>Battlefield|token Rumbling Baloth|Rumbling Baloth>Battlefield|token Rumbling Baloth|Rumbling Baloth>Battlefield|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]"}],
    "Otharri, Suns' Glory"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"self>Battlefield|entered tapped Otharri, Suns' Glory|Otharri, Suns' Glory=Otharri, Suns' Glory 3/3 [Flying,Lifelink,Haste]"}],
    "Paladin of Prahv"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"upkeep",target:"",expected:"command Paladin of Prahv"}],
    "Panoptic Projektor"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Panoptic Projektor"}],
    "Pardic Dragon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Pardic Dragon 5/4 [Flying,Suspend]|continuous+1"}],
    "Path of Ancestry"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"commander",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Patron of the Orochi"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"untap Runeclaw Bear|untap Rumbling Baloth|untap Forest|untap Forest|untap Forest|untap self|untap ~Rumbling Baloth|untap ~Forest"}],
    "Peat Bog"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DEPLETION",3)],setup:"",target:"",expected:"tap self|self DEPLETION-1|pool [0, 0, 2, 0, 0, 0]"}],
    "Peter Parker's Camera"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("FILM",3)],setup:"ability",target:"",expected:"copy ability|Forest>Hand|Wind Drake>Hand"}],
    "Phyrexian Devourer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"corpse",target:"",expected:"self P1P1+2|self=Phyrexian Devourer 3/3"}],
    "Phyrexian Infiltrator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self controller1|~Memnite controller0"}],
    "Pious Kitsune"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("DEVOTION",3)],setup:"",target:"",expected:"life0+1"}],
    "Pirate Ship"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"}],
    "Pizza Face, Gastromancer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0+15"}],
    "Plague Reaver"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"delayed+1"}],
    "Planetarium of Wan Shi Tong"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 2/2|life0-2|Shock>Graveyard"}],
    "Pool of Vigorous Growth"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"token Runeclaw Bear|Runeclaw Bear>Battlefield|Runeclaw Bear=Runeclaw Bear 2/2"}],
    "Potatoes"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"}],
    "Primordial Mist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"command Primordial Mist"}],
    "Princess Yue"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"scry 2/2"}],
    "Prize Wall"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"sticker",target:"",expected:"player0 TICKET+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"sticker",target:"",expected:"sticker"}],
    "Pursuit of Knowledge"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("STUDY",3)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand"}],
    "Pyxis of Pandemonium"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Exile|~Forest>Exile"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Questing Phelddagrif"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token ~Hippo Token|~Hippo Token>Battlefield|self=Questing Phelddagrif 5/5|~Hippo Token=Hippo Token 1/1|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1+2|self=Questing Phelddagrif 4/4 [Protection(B),Protection(R)]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Hand|self=Questing Phelddagrif 4/4 [Flying]|continuous+1"}],
    "Quickening Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Quickening Licid 1/1 [Enchant]|~Memnite=Memnite 1/1 [FirstStrike]|continuous+1"}],
    "Quicksilver Elemental"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"activator",target:"Shivan Dragon",expected:"command Quicksilver Elemental"}],
    "Quicksilver, Brash Blur"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+1|self DOUBLE STRIKE+1|self=Quicksilver, Brash Blur 2/2 [Haste,DoubleStrike]"}],
    "Quintorius, History Chaser"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Hand|Wind Drake>Hand|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 1/1 [Changeling,DoubleStrike,Vigilance]|continuous+1"}],
    "Ragost, Deft Gastronaut"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-3"}],
    "Ral, Izzet Viceroy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem - Ral, Izzet Viceroy"}],
    "Ral, Storm Conduit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"delayed+1"}],
    "Ranger-Captain of Eos"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Ranger-Captain of Eos"}],
    "Rangers' Refueler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|self P1P1+1|self=Rangers' Refueler 4/4|continuous+1"}],
    "Ravenous Amulet"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|self SOUL+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("SOUL",3)],setup:"",target:"",expected:"life1-3"}],
    "Reflection Net"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Rumbling Baloth=Walking Corpse 2/2"}],
    "Relentless X-ATM092"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"self>Battlefield|Relentless X-ATM092 FINALITY+1|entered tapped Relentless X-ATM092|Relentless X-ATM092=Relentless X-ATM092 6/5"}],
    "Relic Golem"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard"}],
    "Relic Vial"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-1|life0+1|Forest>Hand"}],
    "Remote Farm"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DEPLETION",3)],setup:"",target:"",expected:"tap self|self DEPLETION-1|pool [2, 0, 0, 0, 0, 0]"}],
    "Repeat Offender"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Repeat Offender 2/1 [Menace,CantBlock]"}],
    "Resonance Technician"=> &[Case { sacrifice:false,mana:false, index:0, x:1,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"copy spell|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard"}],
    "Returned Phalanx"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Returned Phalanx"}],
    "Rex, Cyber-Hound"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"energy",target:"",expected:"~Shivan Dragon>Exile|~Shivan Dragon BRAIN+1"}],
    "Rhys, the Evermore"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"Runeclaw Bear",expected:"Runeclaw Bear P1P1-2|Runeclaw Bear=Runeclaw Bear 2/2"}],
    "Riku and Riku"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"copy spell|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"memnite",target:"",expected:"copy spell|Memnite>Battlefield|Memnite>Battlefield|Memnite=Memnite 1/1|Memnite=Memnite 1/1"}],
    "Rimefeather Owl"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snow",target:"",expected:"~Forest ICE+1|self=Rimefeather Owl 5/5 [Flying]"}],
    "Rimescale Dragon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snow",target:"",expected:"tap ~Memnite|~Memnite ICE+1"}],
    "Riptide Replicator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Creature Token|Creature Token>Battlefield|Creature Token>Graveyard"}],
    "Rivaz of the Claw"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 2, 0]"}],
    "Rod of Absorption"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Roiling Canopy"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Rootwater Matriarch"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"charm",target:"~Rumbling Baloth",expected:"~Rumbling Baloth controller0"}],
    "Roving Keep"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Roving Keep 7/7 [Defender,Trample]|command Roving Keep|continuous+1"}],
    "Rowan, Fearless Sparkmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 4/1 [FirstStrike]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake dmg1|~Memnite dmg1|~Memnite>Graveyard|~Wind Drake=Wind Drake 2/2 [Flying,CantBlock]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Wind Drake=Wind Drake 2/2 [Flying,Haste]|~Memnite=Memnite 1/1 [Haste]|continuous+1"}],
    "Rowan, Scion of War"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Rowan, Scion of War"}],
    "Runadi, Behemoth Caller"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"haste",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Rune-Brand Juggler"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"cast",target:"~Rumbling Baloth",expected:"~Rumbling Baloth>Graveyard|continuous+1"}],
    "Saheeli Rai"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"scry 1/1|life1-1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Bone Saw|Bone Saw>Battlefield|Bone Saw=Bone Saw [Equip,Haste]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"library",target:"",expected:"Sol Ring>Battlefield|Bone Saw>Battlefield|Memnite>Battlefield|Sol Ring=Sol Ring|Bone Saw=Bone Saw [Equip]|Memnite=Memnite 1/1"}],
    "Saheeli, Sublime Artificer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Bone Saw=Rumbling Baloth 4/4"}],
    "Samite Elder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [Protection(W)]|Universal Automaton=Universal Automaton 1/1 [Changeling,Protection(W)]|Memnite=Memnite 1/1 [Protection(W)]|Rumbling Baloth=Rumbling Baloth 4/4 [Protection(W)]|self=Samite Elder 1/2 [Protection(W)]|continuous+1"}],
    "Sandstone Needle"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[("DEPLETION",3)],setup:"",target:"",expected:"tap self|self DEPLETION-1|pool [0, 0, 0, 2, 0, 0]"}],
    "Sarkhan Vol"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/3 [Haste]|Universal Automaton=Universal Automaton 2/2 [Changeling,Haste]|Memnite=Memnite 2/2 [Haste]|Rumbling Baloth=Rumbling Baloth 5/5 [Haste]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite controller0|~Memnite=Memnite 1/1 [Haste]|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|Dragon Token=Dragon Token 4/4 [Flying]|Dragon Token=Dragon Token 4/4 [Flying]|Dragon Token=Dragon Token 4/4 [Flying]|Dragon Token=Dragon Token 4/4 [Flying]|Dragon Token=Dragon Token 4/4 [Flying]"}],
    "Sarkhan, Dragonsoul"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth dmg1|~Wind Drake dmg1|~Memnite dmg1|life1-1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-4"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"dragon",target:"",expected:"Shivan Dragon>Battlefield|Shivan Dragon=Shivan Dragon 5/5 [Flying]"}],
    "Sarkhan, Fireblood"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Graveyard|Forest>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"pool [0, 0, 1, 1, 0, 0]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|token Dragon Token|Dragon Token>Battlefield|Dragon Token=Dragon Token 5/5 [Flying]|Dragon Token=Dragon Token 5/5 [Flying]|Dragon Token=Dragon Token 5/5 [Flying]|Dragon Token=Dragon Token 5/5 [Flying]"}],
    "Sash and Waistcoat, Unmen"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Battlefield|face down Forest|Forest= 2/2"}],
    "Scepter of Empires"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-1"}],
    "Scientist Supreme of A.I.M."=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ability",target:"",expected:"copy ability|Forest>Hand|Wind Drake>Hand"}],
    "Scion of the Ur-Dragon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"dragon",target:"",expected:"reveal1|Shivan Dragon>Graveyard|self=Shivan Dragon 5/5 [Flying]"}],
    "Scroll of Fate"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Battlefield|face down Walking Corpse|Walking Corpse= 2/2"}],
    "Sea Gate Wreckage"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"empty",target:"",expected:"Forest>Hand"}],
    "Seasinger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite controller0"}],
    "Sekki, Seasons' Guide"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"tribe",target:"",expected:"Sekki, Seasons' Guide P1P1+8|self>Battlefield|Sekki, Seasons' Guide=Sekki, Seasons' Guide 8/8 [EtbCounter(P1P1, Fixed(8))]"}],
    "Serra's Hymn"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("VERSE",2)],setup:"",target:"",expected:"~Wind Drake Shield(1)|~Memnite Shield(1)"}],
    "Sethron, Hurloon General"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Universal Automaton=Universal Automaton 2/1 [Changeling,Menace,Haste]|self=Sethron, Hurloon General 5/4 [Menace,Haste]|continuous+1"}],
    "Seven of Nine, Unassimilated"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snow",target:"",expected:"self=Seven of Nine, Unassimilated 7/9|continuous+1"}],
    "Shadows of the Past"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"grave",target:"",expected:"life1-2|life0+2"}],
    "Shadowspear"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hexproof",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|continuous+1"}],
    "Shattergang Brothers"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"enchantment",target:"",expected:"~Rumbling Baloth>Graveyard"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"enchantment",target:"",expected:"~Memnite>Graveyard"},Case { sacrifice:true,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"enchantment",target:"",expected:"~Exploration>Graveyard"}],
    "Shell of the Last Kappa"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shockSelf",target:"",expected:"Shock>Exile"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Shelldock Isle"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Shifting Ceratops"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Shifting Ceratops 5/4 [Protection(U),Reach]|continuous+1"}],
    "Shore Leave Planet"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self +artifact|self=Rumbling Baloth 4/4"}],
    "Sibsig's Artisan"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Rumbling Baloth P1P1+3|Rumbling Baloth=Rumbling Baloth 7/7|continuous+1"}],
    "Sifa Grent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Wind Drake Goaded(PlayerId(0))|~Memnite Goaded(PlayerId(0))"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Forest>Exile|~Wind Drake>Exile|command Sifa Grent"}],
    "Simic Ascendancy"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Rumbling Baloth P1P1+1|self GROWTH+1|Rumbling Baloth=Rumbling Baloth 5/5"}],
    "Simic Fluxmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("P1P1",3)],setup:"",target:"",expected:"self P1P1-1|~Memnite P1P1+1|self=Simic Fluxmage 3/4 [Evolve]|~Memnite=Memnite 2/2"}],
    "Sita Varma, Masked Racer"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|Runeclaw Bear=Runeclaw Bear 4/4|Universal Automaton=Universal Automaton 4/4 [Changeling]|Memnite=Memnite 4/4|self=Sita Varma, Masked Racer 4/5|continuous+1"}],
    "Sivriss, Nightmare Speaker"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|life1-3"}],
    "Skeletal Vampire"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Bat Token|Bat Token>Battlefield|token Bat Token|Bat Token>Battlefield|Bat Token=Bat Token 1/1 [Flying]|Bat Token=Bat Token 1/1 [Flying]"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"regen self"}],
    "Skeleton Ship"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite M1M1+1|~Memnite>Graveyard"}],
    "Skirk Alarmist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"face up Runeclaw Bear|delayed+1"}],
    "Slick Imitator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"speed",target:"",expected:"copy spell|life0-2|Shock>Graveyard|life1-2|Shock>Graveyard"}],
    "Smoke Teller"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"face",target:"",expected:"saw ~Rumbling Baloth"}],
    "Solar Array"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|command Solar Array|pool [0, 0, 0, 0, 1, 0]"}],
    "Sorin, Grim Nemesis"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg2|life0+2|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|token Vampire Knight Token|Vampire Knight Token>Battlefield|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]|Vampire Knight Token=Vampire Knight Token 1/1 [Lifelink]"}],
    "Sorin, Vengeful Bloodlord"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"B",expected:"life1-1|life0+1"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2 [Lifelink]|continuous+1"}],
    "Soul Separator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Exile|token Memnite|Memnite>Battlefield|token Zombie Token|Zombie Token>Battlefield|Memnite=Memnite 1/1 [Flying]|Zombie Token=Zombie Token 1/1"}],
    "Soul of Mirrodin"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|entered tapped Memnite|Memnite=Memnite 1/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Memnite>Battlefield|entered tapped Memnite|Memnite=Memnite 1/1"}],
    "Soul of Theros"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4 [FirstStrike,Lifelink]|Universal Automaton=Universal Automaton 3/3 [Changeling,FirstStrike,Lifelink]|Memnite=Memnite 3/3 [FirstStrike,Lifelink]|Rumbling Baloth=Rumbling Baloth 6/6 [FirstStrike,Lifelink]|self=Soul of Theros 8/8 [Vigilance,FirstStrike,Lifelink]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/4 [FirstStrike,Lifelink]|Universal Automaton=Universal Automaton 3/3 [Changeling,FirstStrike,Lifelink]|Memnite=Memnite 3/3 [FirstStrike,Lifelink]|Rumbling Baloth=Rumbling Baloth 6/6 [FirstStrike,Lifelink]|continuous+1"}],
    "Spawnsire of Ulamog"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"side",target:"",expected:"token Eldrazi Spawn Token|Eldrazi Spawn Token>Battlefield|token Eldrazi Spawn Token|Eldrazi Spawn Token>Battlefield|Eldrazi Spawn Token=Eldrazi Spawn Token 0/1|Eldrazi Spawn Token=Eldrazi Spawn Token 0/1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"side",target:"",expected:"Ulamog's Crusher>Battlefield|Ulamog's Crusher=Ulamog's Crusher 8/8 [Annihilator(2)]"}],
    "Spiked Pit Trap"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"roll 16|~Memnite dmg5|token Treasure Token|Treasure Token>Battlefield|~Memnite>Graveyard|Treasure Token=Treasure Token"}],
    "Spinerock Knoll"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 1, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Staff of Compleation"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self>Graveyard"},Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|life0-2|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|Rumbling Baloth P1P1+1|~Rumbling Baloth P1P1+1|~Wind Drake P1P1+1|~Memnite P1P1+1|Runeclaw Bear=Runeclaw Bear 5/5|Universal Automaton=Universal Automaton 4/4 [Changeling]|Memnite=Memnite 4/4|Rumbling Baloth=Rumbling Baloth 7/7|~Rumbling Baloth=Rumbling Baloth 7/7|~Wind Drake=Wind Drake 5/5 [Flying]|~Memnite=Memnite 4/4"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[],setup:"tapself",target:"",expected:"untap self"}],
    "Stallion of Ashmouth"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Stallion of Ashmouth 4/4|continuous+1"}],
    "Stardew Valley"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Food Token|Food Token>Battlefield|Food Token=Food Token"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self controller1"}],
    "Stinging Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Stinging Licid 1/1 [Enchant]|continuous+1"}],
    "Stocking the Pantry"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("SUPPLY",3)],setup:"",target:"",expected:"Forest>Hand"}],
    "Storm Elemental"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"snowTop",target:"",expected:"tap ~Wind Drake"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"snowTop",target:"",expected:"self=Storm Elemental 4/5 [Flying]|continuous+1"}],
    "Story Circle"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"chosen",target:"",expected:"command Story Circle"}],
    "Sunken Palace"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Island|tap Wastes|tap self|Walking Corpse>Exile|Shock>Exile|Island>Exile|Bone Saw>Exile|Forest>Exile|Hill Giant>Exile|Memnite>Exile|pool [0, 1, 0, 0, 0, 0]"}],
    "Surveillance Phantasm"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Graveyard|surveil 1/1"}],
    "Survivor's Med Kit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"rad",target:"",expected:"player1 RAD-3|self>Graveyard"}],
    "Symbiote Spider-Man"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"",target:"",expected:"Rumbling Baloth P1P1+1|Rumbling Baloth=Rumbling Baloth 5/5|continuous+1"}],
    "Symbiotic Deployment"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "T'Chaka, Venerable King"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"commander",target:"",expected:"monarch0"}],
    "Taigam, Sidisi's Hand"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1"}],
    "Tainted Specter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Shock>Library"}],
    "Tameshi, Reality Architect"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Tangletrove Kelp"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Task Mage Assembly"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"}],
    "Tato Farmer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"mill",target:"",expected:"Forest>Battlefield|player0 RAD+2|entered tapped Forest|Forest=Forest"}],
    "Teferi, Timebender"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Bone Saw"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"life0+2|Forest>Hand|Wind Drake>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"pool [0, 0, 0, 0, 0, 0]|step 0 Upkeep"}],
    "Tempting Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Tempting Licid 2/2 [Enchant]|~Memnite=Memnite 1/1 [AllMustBlock(None)]|continuous+1"}],
    "Termination Facilitator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite BOUNTY+1"}],
    "Tetzimoc, Primal Death"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"~Memnite PREY+1"}],
    "Tezzeret the Schemer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Etherium Cell|Etherium Cell>Battlefield|Etherium Cell=Etherium Cell"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard|continuous+1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tezzeret the Schemer"}],
    "Tezzeret, Artifice Master"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Thopter Token|Thopter Token>Battlefield|Thopter Token=Thopter Token 1/1 [Flying]"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tezzeret, Artifice Master"}],
    "The Animus"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"animus",target:"",expected:"Isamaru, Hound of Konda=Walking Corpse 2/2"}],
    "The Archimandrite"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tribe",target:"",expected:"Forest>Hand"}],
    "The Biblioplex"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"empty",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"empty",target:"",expected:"Forest>Graveyard"}],
    "The Blackstaff of Waterdeep"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Bone Saw=Bone Saw 4/4 [Equip]|continuous+1"}],
    "The Book of Vile Darkness"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"vecna",target:"",expected:"token Vecna|Vecna>Battlefield|Forest>Hand|life0-2|Vecna=Vecna 8/8 [Indestructible]"}],
    "The Capitoline Triad"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"historic",target:"",expected:"Runeclaw Bear=Runeclaw Bear 9/9|Universal Automaton=Universal Automaton 9/9 [Changeling]|Memnite=Memnite 9/9|Rumbling Baloth=Rumbling Baloth 9/9|self=The Capitoline Triad 9/9|command Emblem — The Capitoline Triad"}],
    "The Crafter"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Bling|Bling>Battlefield|Bling=Bling [Equip]"}],
    "The Ever-Changing 'Dane"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Rumbling Baloth 4/4"}],
    "The Face of Boe"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"suspend",target:"",expected:"tap Island|Forest>Hand|Wind Drake>Hand|Shock>Hand|Ancestral Vision>Graveyard"}],
    "The Fire Nation Drill"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"hexproof",target:"",expected:"~Slippery Bogle=Slippery Bogle 1/1|command The Fire Nation Drill"}],
    "The Grand Goatnapper"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"~Memnite +Goat|continuous+1|new hand Goatnap"}],
    "The Irencrag"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"}],
    "The Jolly Balloon Man"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Rumbling Baloth|Rumbling Baloth>Battlefield|Rumbling Baloth=Rumbling Baloth 1/1 [Flying,Haste]"}],
    "The Mycosynth Gardens"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"relic",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"relic",target:"",expected:"tap Wastes|tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"relic",target:"",expected:"self +artifact|self=Mind Stone"}],
    "The One Ring"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self BURDEN+1|Forest>Hand"}],
    "The Pride of Hull Clade"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=The Pride of Hull Clade 3/15 [Defender]|command The Pride of Hull Clade|continuous+2"}],
    "The Scarab God"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Runeclaw Bear>Exile|token Runeclaw Bear|Runeclaw Bear>Battlefield|Runeclaw Bear=Runeclaw Bear 4/4"}],
    "The Scorpion God"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite M1M1+1|~Memnite>Graveyard|Forest>Hand"}],
    "The Soul Stone"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"harnessed self"}],
    "The World Tree"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"god",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"god",target:"",expected:"God-Eternal Oketra>Battlefield|God-Eternal Oketra=God-Eternal Oketra 3/6 [DoubleStrike]"}],
    "Thelon of Havenwood"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"fungus",target:"",expected:"Universal Automaton SPORE+1|Universal Automaton=Universal Automaton 2/2 [Changeling]"}],
    "Thespian's Stage"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Forest"}],
    "Thomil, the Destroyer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Zombie Token|Zombie Token>Battlefield|Zombie Token=Zombie Token 2/2"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|pool [0, 0, 3, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Lord of the Pit|Lord of the Pit>Battlefield|Lord of the Pit=Lord of the Pit 7/7 [Flying,Trample]"}],
    "Thorin, Company's Leader"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 2/2 [DoubleStrike]|Universal Automaton=Universal Automaton 1/1 [Changeling,DoubleStrike]|Memnite=Memnite 1/1 [DoubleStrike]|Rumbling Baloth=Rumbling Baloth 4/4 [DoubleStrike]|self=Thorin, Company's Leader 4/5 [DoubleStrike]|continuous+1"}],
    "Thought Lash"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"player0 Shield(1)"}],
    "Thundercloud Elemental"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap Runeclaw Bear|tap Universal Automaton|tap Memnite|tap ~Wind Drake|tap ~Memnite"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Wind Drake=Wind Drake 2/2|continuous+1"}],
    "Thunderstaff"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear=Runeclaw Bear 3/2|continuous+1"}],
    "Tibalt, the Fiend-Blooded"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Forest>Hand|Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life1-4"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Rumbling Baloth controller0|~Wind Drake controller0|~Memnite controller0|Runeclaw Bear=Runeclaw Bear 2/2 [Haste]|Universal Automaton=Universal Automaton 1/1 [Changeling,Haste]|Memnite=Memnite 1/1 [Haste]|Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Rumbling Baloth=Rumbling Baloth 4/4 [Haste]|~Wind Drake=Wind Drake 2/2 [Flying,Haste]|~Memnite=Memnite 1/1 [Haste]|continuous+1"}],
    "Timberline Ridge"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self DEPLETION+1|pool [0, 0, 0, 0, 1, 0]"}],
    "Tomb Tyrant"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"zombies",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 3/3"}],
    "Torchling"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"untap self"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"required block"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"shockCard",target:"",expected:"life0-2|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:3, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"self=Torchling 4/2|continuous+1"},Case { sacrifice:false,mana:false, index:4, x:0,zone:"battlefield",seed:&[],setup:"tapped",target:"",expected:"self=Torchling 2/4|continuous+1"}],
    "Torture Chamber"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("PAIN",3)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"}],
    "Tourach's Gate"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"self TIME+3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"hand",seed:&[],setup:"aura",target:"",expected:"Runeclaw Bear=Runeclaw Bear 4/1|continuous+1"}],
    "Tower Worker"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"}],
    "Trackhand Trainer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Forest>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Training Grounds>Battlefield|Training Grounds=Training Grounds"}],
    "Trailtracker Scout"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Transmogrifying Licid"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self on ~Memnite|self=Transmogrifying Licid 2/2 [Enchant]|~Memnite=Memnite 2/2|continuous+1"}],
    "Trap Digger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Wastes TRAP+1"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"Runeclaw Bear dmg3|Runeclaw Bear>Graveyard"}],
    "Trap Runner"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"attack",target:"",expected:"blocked"}],
    "Tree of Perdition"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life1-27|self=Tree of Perdition 0/40 [Defender]|continuous+1"}],
    "Tree of Redemption"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0-27|self=Tree of Redemption 0/40 [Defender]|continuous+1"}],
    "Trenzalore Clocktower"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self TIME+1|pool [0, 1, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("TIME",12)],setup:"",target:"",expected:"Walking Corpse>Library|Shock>Library|Island>Library|Bone Saw>Library|Forest>Library|Hill Giant>Library|Memnite>Library|Walking Corpse>Library|Forest>Library|Memnite>Library|Shock>Library|Memnite>Hand|Island>Hand|Plains>Hand|Memnite>Hand|Wind Drake>Hand|Island>Hand|Island>Hand"}],
    "Triassic Egg"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self HATCHLING+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("HATCHLING",3)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Trumpeting Carnosaur"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"}],
    "Twitching Doll"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self NEST+1|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("NEST",3)],setup:"",target:"",expected:"token Spider Token|Spider Token>Battlefield|token Spider Token|Spider Token>Battlefield|token Spider Token|Spider Token>Battlefield|Spider Token=Spider Token 2/2 [Reach]|Spider Token=Spider Token 2/2 [Reach]|Spider Token=Spider Token 2/2 [Reach]"}],
    "Tyvar Kell"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling,Deathtouch]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"token Elf Warrior Token|Elf Warrior Token>Battlefield|Elf Warrior Token=Elf Warrior Token 1/1"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Tyvar Kell"}],
    "Tyvar, Jubilant Brawler"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"untap ~Memnite"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"tapped",target:"",expected:"Forest>Graveyard|Wind Drake>Graveyard|Shock>Graveyard|Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Uchbenbak, the Great Mistake"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"graveyard",seed:&[],setup:"grave",target:"",expected:"Uchbenbak, the Great Mistake FINALITY+1|self>Battlefield|Uchbenbak, the Great Mistake=Uchbenbak, the Great Mistake 6/4 [Vigilance,Menace]"}],
    "Ugin, the Spirit Dragon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg3|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:2,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Exile|~Exploration>Exile"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"life0+7|Forest>Hand|Wind Drake>Hand|Shock>Hand|Memnite>Hand|Plains>Hand|Island>Hand|Forest>Hand|Walking Corpse>Battlefield|Forest>Battlefield|Memnite>Battlefield|Forest>Battlefield|Wind Drake>Battlefield|Memnite>Battlefield|Plains>Battlefield|Walking Corpse=Walking Corpse 2/2|Forest=Forest|Memnite=Memnite 1/1|Forest=Forest|Wind Drake=Wind Drake 2/2 [Flying]|Memnite=Memnite 1/1|Plains=Plains"}],
    "Unctus, Grand Metatect"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"Runeclaw Bear",expected:"Runeclaw Bear +artifact|Runeclaw Bear=Runeclaw Bear 3/3|continuous+1"}],
    "Underrealm Lich"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self=Underrealm Lich 4/3 [Indestructible]|continuous+1"}],
    "Urborg"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 1, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"firstStrike",target:"~White Knight",expected:"~White Knight=White Knight 2/2 [Protection(B)]|continuous+1"}],
    "Valentina Allegra de Fontaine"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard|Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]"}],
    "Vedalken Anatomist"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite M1M1+1|tap ~Memnite|~Memnite>Graveyard"}],
    "Veko, Death's Doorkeeper"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Memnite>Hand|continuous+1"}],
    "Veldt"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self DEPLETION+1|pool [1, 0, 0, 0, 0, 0]"}],
    "Vengeful Archon"=> &[Case { sacrifice:false,mana:false, index:0, x:2,zone:"battlefield",seed:&[],setup:"",target:"",expected:"player0 Shield(2)"}],
    "Verdant Dread"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"conjure",target:"",expected:"Verdant Dread>Battlefield|Forest>Battlefield|Wind Drake>Graveyard|Shock>Battlefield|Memnite>Graveyard|Verdant Dread=Verdant Dread|face down Forest|Forest= 2/2|face down Shock|Shock= 2/2"}],
    "Vexing Puzzlebox"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|roll 16|self CHARGE+16|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("CHARGE",100)],setup:"",target:"",expected:"Memnite>Battlefield|Memnite=Memnite 1/1"}],
    "Vexing Shusher"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"shock",target:"",expected:"life1-2|Shock>Graveyard|command Vexing Shusher"}],
    "Vilis, Broker of Blood"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand|~Memnite>Graveyard|continuous+1"}],
    "Villainous Hideout"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"},Case { sacrifice:false,mana:true, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Walking Corpse>Graveyard|Universal Automaton P1P1+1|Universal Automaton=Universal Automaton 2/2 [Changeling]"}],
    "Vivien of the Arkbow"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+2|~Memnite=Memnite 3/3"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear=Runeclaw Bear 6/6 [Trample]|Universal Automaton=Universal Automaton 5/5 [Changeling,Trample]|Memnite=Memnite 5/5 [Trample]|Rumbling Baloth=Rumbling Baloth 8/8 [Trample]|continuous+1"}],
    "Vivien, Arkbow Ranger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"side",target:"",expected:"~Wind Drake P1P1+1|~Memnite P1P1+1|~Wind Drake=Wind Drake 3/3 [Flying,Trample]|~Memnite=Memnite 2/2 [Trample]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"side",target:"",expected:"~Memnite dmg1|~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"side",target:"",expected:"reveal1|Ulamog's Crusher>Hand"}],
    "Vivien, Nature's Avenger"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+3|~Memnite=Memnite 4/4"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"reveal2|Wind Drake>Hand|Forest>Library"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite=Memnite 11/11 [Trample]|continuous+1"}],
    "Vizkopa Guildmage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite=Memnite 1/1 [Lifelink]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Vizkopa Guildmage"}],
    "Vodalian Knights"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Vodalian Knights 2/2 [FirstStrike,Flying]|continuous+1"}],
    "Volatile Chimera"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"self=Walking Corpse 2/2"}],
    "Volrath's Shapeshifter"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Walking Corpse>Graveyard|self=Walking Corpse 2/2"}],
    "Volrath, the Shapestealer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"self +artifact|self=Memnite 7/5"}],
    "Vraska, Golgari Queen"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear>Graveyard|life0+1|Forest>Hand"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Exploration>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"command Emblem — Vraska, Golgari Queen"}],
    "Vraska, Regal Gorgon"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite P1P1+1|~Memnite=Memnite 2/2 [Menace]|continuous+1"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"~Memnite>Graveyard"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[("LOYALTY",12)],setup:"",target:"",expected:"Runeclaw Bear P1P1+3|Universal Automaton P1P1+3|Memnite P1P1+3|Rumbling Baloth P1P1+3|Runeclaw Bear=Runeclaw Bear 5/5|Universal Automaton=Universal Automaton 4/4 [Changeling]|Memnite=Memnite 4/4|Rumbling Baloth=Rumbling Baloth 7/7"}],
    "Walking Desecration"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Walking Desecration"}],
    "Wall of Deceit"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"face down self|self= 2/2"}],
    "Wall of One Thousand Cuts"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Wall of One Thousand Cuts"}],
    "Wall of Wonder"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Wall of Wonder 5/1 [Defender]|command Wall of Wonder|continuous+1"}],
    "Wand of the Elements"=> &[Case { sacrifice:true,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Elemental Token|Elemental Token>Battlefield|Elemental Token=Elemental Token 2/2 [Flying]"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"token Elemental Token|Elemental Token>Battlefield|Elemental Token=Elemental Token 3/3"}],
    "Wand of the Worldsoul"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Wand of the Worldsoul"}],
    "Wandering Mage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Memnite Shield(2)"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self Shield(1)"},Case { sacrifice:false,mana:false, index:2, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"player1 Shield(2)"}],
    "Wandertale Mentor"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 1, 0]"}],
    "Warden of the Wall"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [0, 0, 0, 0, 0, 1]"}],
    "Warp Speed"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand|Wind Drake>Hand"}],
    "Water Weird"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self=Water Weird 4/3|continuous+1"}],
    "Weaver of Harmony"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"ability",target:"",expected:"copy ability|Forest>Hand|Wind Drake>Hand"}],
    "Whisperwood Elemental"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Whisperwood Elemental"}],
    "Wild Research"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"research",target:"",expected:"reveal1|Exploration>Hand|Shock>Graveyard"},Case { sacrifice:false,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"research",target:"",expected:"reveal1|Shock>Hand|Shock>Graveyard"}],
    "Will, Scion of Peace"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Will, Scion of Peace"}],
    "Windbrisk Heights"=> &[Case { sacrifice:false,mana:true, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|pool [1, 0, 0, 0, 0, 0]"},Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"exile",target:"",expected:"Walking Corpse>Battlefield|Walking Corpse=Walking Corpse 2/2"}],
    "Wirefly Hive"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"coin",target:"",expected:"coin true|token Wirefly|Wirefly>Battlefield|Wirefly=Wirefly 2/2 [Flying]"}],
    "Witch-king of Angmar"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap self|self=Witch-king of Angmar 5/3 [Flying,Indestructible]|continuous+1"}],
    "Wonder Man, Hollywood Hero"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"self P1P1+2|self=Wonder Man, Hollywood Hero 6/6 [Flying]"}],
    "Words of Waste"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Words of Waste"}],
    "Words of Wilding"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Words of Wilding"}],
    "Words of Worship"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"command Words of Worship"}],
    "Writ of Passage"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"upkeep",target:"",expected:"command Writ of Passage"}],
    "Xantcha, Sleeper Agent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"life0-2|Forest>Hand"}],
    "Xavier Sal, Infested Captain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"populate",target:"",expected:"token Runeclaw Bear|Runeclaw Bear>Battlefield|Runeclaw Bear=Runeclaw Bear 2/2"},Case { sacrifice:true,mana:false, index:1, x:0,zone:"battlefield",seed:&[],setup:"counters",target:"",expected:"Runeclaw Bear P1P1+1|Universal Automaton P1P1+1|Memnite P1P1+1|~Rumbling Baloth P1P1+1|~Wind Drake P1P1+1|~Memnite P1P1+1|Runeclaw Bear=Runeclaw Bear 5/5|Universal Automaton=Universal Automaton 4/4 [Changeling]|Memnite=Memnite 4/4|~Rumbling Baloth=Rumbling Baloth 7/7|~Wind Drake=Wind Drake 5/5 [Flying]|~Memnite=Memnite 4/4"}],
    "Yawgmoth's Bargain"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"Forest>Hand"}],
    "Yenna, Redtooth Regent"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"extraEnchant",target:"",expected:"token Glorious Anthem|Glorious Anthem>Battlefield|Runeclaw Bear=Runeclaw Bear 4/4|Universal Automaton=Universal Automaton 3/3 [Changeling]|Memnite=Memnite 3/3|Rumbling Baloth=Rumbling Baloth 6/6|self=Yenna, Redtooth Regent 6/6|Glorious Anthem=Glorious Anthem"}],
    "Zareth San, the Trickster"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"hand",seed:&[],setup:"attack",target:"",expected:"self>Battlefield|entered tapped Zareth San, the Trickster|Zareth San, the Trickster=Zareth San, the Trickster 4/4 [Flash]"}],
    "Zellix, Sanity Flayer"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"~Forest>Graveyard|~Wind Drake>Graveyard|~Shock>Graveyard|token Horror Token|Horror Token>Battlefield|Horror Token=Horror Token 1/1"}],
    "Zevlor, Elturel Exile"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"delayed+1"}],
    "Zygon Infiltrator"=> &[Case { sacrifice:false,mana:false, index:0, x:0,zone:"battlefield",seed:&[],setup:"",target:"",expected:"tap ~Memnite|~Memnite STUN+1|self +artifact|self=Memnite 1/1"}],
_=>panic!("no activation plan for {n}"),
}}
fn label(g: &Game, id: ObjectId, c: ObjectId) -> String {
    if id == c {
        return "self".into();
    }
    let o = g.obj(c);
    format!("{}{}", if o.owner == A { "" } else { "~" }, o.card.name)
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
fn setup(db: &mut Db, n: &str, p: &Case) -> (Game, ObjectId) {
    let (mut g, id) = fixture(db, n, p.zone, |f| {
        let a = &mut f["players"][0];
        match p.setup {
            "exile" if n == "Shelldock Isle" => a["library"] = json!(["Forest", "Memnite"]),
            "exile" if n == "Clive's Hideaway" => {
                for c in [
                    "Isamaru, Hound of Konda",
                    "Ragavan, Nimble Pilferer",
                    "Thalia, Guardian of Thraben",
                    "Griselbrand",
                ] {
                    plus(f, 0, "battlefield", c)
                }
            }
            "exile" if n == "Howltooth Hollow" => {
                a["hand"] = json!([]);
                f["players"][1]["hand"] = json!([])
            }
            "exile" if n == "Mosswort Bridge" => plus(f, 0, "battlefield", "Rumbling Baloth"),
            "merfolk" => {
                for _ in 0..7 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "extraEnchant" => plus(f, 0, "battlefield", "Glorious Anthem"),
            "hexproof" => plus(f, 1, "battlefield", "Slippery Bogle"),
            "firstStrike" => plus(f, 1, "battlefield", "White Knight"),
            "white" => f["players"][1]["library"]
                .as_array_mut()
                .unwrap()
                .insert(0, json!("Savannah Lions")),
            "cellar" => plus(f, 0, "library", "Memnite"),
            "anthem" => front(f, "Runeclaw Bear"),
            "energy" if n == "Rex, Cyber-Hound" => {
                f["players"][0]["graveyard"] = json!([]);
                f["players"][1]["graveyard"] = json!(["Shivan Dragon"])
            }
            "equipment" => front(f, "Bone Saw"),
            "forest" => a["hand"] = json!(["Forest"]),
            "research" => front(f, "Exploration"),
            "big" => front(f, "Ulamog's Crusher"),
            "hero" => front(f, "Isamaru, Hound of Konda"),
            "activator" => plus(f, 0, "battlefield", "Shivan Dragon"),
            "empty" => a["hand"] = json!([]),
            "zombie" => {
                front(f, "Swamp");
                front(f, "Walking Corpse");
            }
            "gate" => front(f, "Azorius Guildgate"),
            "web" => front(f, "Arachnus Web"),
            "mountain" => front(f, "Mountain"),
            "snowTop" => front(f, "Snow-Covered Island"),
            "corpse" => front(f, "Walking Corpse"),
            "dragon" => front(f, "Shivan Dragon"),
            "library" => a["library"] = json!(["Memnite", "Bone Saw", "Sol Ring", "Forest"]),
            "god" => front(f, "God-Eternal Oketra"),
            "hoplite" => front(f, "Sunlit Hoplite"),
            "holy" => plus(f, 0, "graveyard", "Holy Strength"),
            "pirate" => plus(f, 0, "graveyard", "Universal Automaton"),
            "fungus" => plus(f, 0, "graveyard", "Universal Automaton"),
            "green" => plus(f, 0, "hand", "Runeclaw Bear"),
            "zombies" | "grave" => {
                for _ in 0..3 {
                    plus(f, 0, "graveyard", "Walking Corpse")
                }
            }
            "historic" => {
                for _ in 0..4 {
                    plus(f, 0, "graveyard", "Darksteel Colossus")
                }
            }
            "foeGrave" => {
                for _ in 0..3 {
                    plus(f, 1, "graveyard", "Forest")
                }
            }
            "snow" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Snow-Covered Island")
                }
            }
            "blue" => {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Wind Drake")
                }
            }
            "vampire" => plus(f, 1, "battlefield", "Universal Automaton"),
            "wall" => plus(f, 0, "battlefield", "Wall of Wood"),
            "relic" => plus(f, 0, "battlefield", "Mind Stone"),
            "legendary" => {
                plus(f, 0, "battlefield", "Bow of Nylea");
            }
            "enchantment" => plus(f, 0, "battlefield", "Exploration"),
            "nonbasic" => plus(f, 1, "battlefield", "Azorius Guildgate"),
            "artifacts" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Memnite")
                }
            }
            "tribe" => {
                for _ in 0..7 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "fountain" => {
                for _ in 0..12 {
                    plus(f, 0, "battlefield", "Memnite");
                    plus(f, 0, "battlefield", "Plains")
                }
            }
            "oko" => plus(f, 0, "battlefield", "Oko, Thief of Crowns"),
            "speed" => plus(f, 0, "battlefield", "Goblin Piker"),
            "suspend" => plus(f, 0, "hand", "Ancestral Vision"),
            "vecna" => {
                plus(f, 0, "battlefield", "Eye of Vecna");
                plus(f, 0, "battlefield", "Hand of Vecna")
            }
            "attack" if n == "Maze of Shadows" => plus(f, 0, "battlefield", "Dauthi Slayer"),

            "attack" => {}
            "conjure" if n == "Gilt-Leaf Alchemist" => {
                for _ in 0..2 {
                    plus(f, 0, "graveyard", "Universal Automaton")
                }
            }
            _ => (),
        }
    });
    for &(k, b) in p.seed {
        seed(&mut g, id, k, b);
    }
    settle(&mut g);
    let bear = field(&g, A, "Runeclaw Bear");
    let foe = field(&g, B, "Rumbling Baloth");
    let saw = field(&g, A, "Bone Saw");
    let auto = field(&g, A, "Universal Automaton");
    let forest = field(&g, A, "Forest");
    let mut id = id;
    match p.setup {
        "cast" => {
            go(&mut g, Action::cast(id, vec![]));
            settle(&mut g);
            id = field(&g, A, n);
        }
        "depths" => {
            g.dev(DevOp::Move {
                card: id,
                zone: Battlefield,
                bottom: false,
            })
            .unwrap();
            settle(&mut g);
            id = field(&g, A, n);
        }
        "prepare" => {
            let script="Name:Student\nManaCost:W\nTypes:Creature Human\nPT:2/2\nAlternateMode:Prepare\nALTERNATE\nName:Study\nManaCost:U\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1";
            let c = g.create_card(
                A,
                Db::from_texts([script]).get("Student").unwrap(),
                Battlefield,
            );
            modify(&mut g, c).controlled_since = 1;
            g.refresh();
            if p.index == 0 {
                attack(&mut g, &[c]);
                until(&mut g, |h| h.step == Step::Main2 && quiet(h));
            }
        }
        "animus" => {
            g.create_card(A, db.get("Isamaru, Hound of Konda").unwrap(), Battlefield);
            let c = g.create_card(A, db.get("Walking Corpse").unwrap(), Exile);
            seed(&mut g, c, "MEMORY", 1);
        }
        "control" => {
            modify(&mut g, bear).controller = B;
        }
        "licid" => {
            g = activate(&g, id, 0, Some(O(bear)), 0).after;
        }
        "ptSticker" => {
            let mut page=Db::from_texts(["Name:Test Page\nManaCost:no cost\nTypes:Stickers\nK:StickerSheet:STK1\nSVar:STK1:Kind$ PT | Power$ 3 | Toughness$ 3"]);
            g.set_sticker_sheets(A, vec![page.get("Test Page").unwrap()]);
            let spec = g.seat.sticker_sheets[&A][0][0].spec.clone();
            g.seat.stickers.insert(
                bear,
                vec![mtg_engine::seat::sticker::AppliedSticker {
                    owner: A,
                    sheet_idx: 0,
                    entry_idx: 0,
                    spec,
                }],
            );
        }
        "tapself" => tapped(&mut g, id),
        "foeShock" => {
            g.mem.objs.entry(id).or_default().chosen_player = Some(B);
            g.dev(DevOp::Mana {
                player: B,
                colors: vec![3],
                amount: 1,
            })
            .unwrap();
            let c = *g
                .player(B)
                .hand
                .iter()
                .find(|&&c| g.obj(c).card.name == "Shock")
                .unwrap();
            answer(&mut g);
            go(&mut g, Action::cast(c, vec![P(A)]));
            until(&mut g, |h| h.priority == Some(A));
        }
        "shock" | "merfolk" => cast(&mut g, db, "Shock", vec![P(B)]),
        "shockSelf" => cast(&mut g, db, "Shock", vec![P(A)]),
        "shockCard" => cast(&mut g, db, "Shock", vec![O(id)]),
        "sorcery" => cast(&mut g, db, "Lava Spike", vec![P(B)]),
        "memnite" => cast(&mut g, db, "Memnite", vec![]),
        "trigger" => {
            cast(&mut g, db, "Elvish Visionary", vec![]);
            until(&mut g, |h| h.stack.last().is_some_and(|s| s.card.is_none()));
        }
        "ability" => {
            let t = if n == "Weaver of Harmony" {
                "Greed"
            } else {
                "Jayemdae Tome"
            };
            let c = g.create_card(A, db.get(t).unwrap(), Battlefield);
            g.refresh();
            let a = g
                .legal_actions_of_card(A, c)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            go(&mut g, a);
        }
        "upkeep" => {
            until(&mut g, |h| {
                h.active == A && h.step == Step::Upkeep && quiet(h)
            });
            if n == "Marjhan" {
                tapped(&mut g, id)
            }
        }
        "opponent" => until(&mut g, |h| {
            h.active == B && h.step == Step::Main1 && h.priority == Some(A) && quiet(h)
        }),
        "tapfoe" => tapped(&mut g, foe),
        "tapped" => {
            for c in g.battlefield.clone() {
                if c != id || n == "Torchling" {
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
        "counters" | "move" => {
            if n == "Leech Bonder" {
                tapped(&mut g, id)
            }
            for c in g.battlefield.clone() {
                if c != id && g.card_view(c).power.is_some() {
                    seed(&mut g, c, "P1P1", 2)
                }
            }
        }
        "charge" => seed(&mut g, saw, "CHARGE", 4),
        "energy" => {
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 3,
            })
            .unwrap();
        }
        "coin" => g.rng = mtg_engine::rng::Rng::new(2),
        "highRoll" => {
            g.dev(DevOp::RigRoll {
                result: if n == "Ground Pounder" { 6 } else { 20 },
            })
            .unwrap();
        }
        "haste" => seed(&mut g, bear, "P1P1", 3),

        "rad" => {
            g.dev(DevOp::PlayerCounters {
                player: B,
                kind: kind("RAD"),
                delta: 3,
            })
            .unwrap();
        }
        "void" => {
            let c = g.create_card(B, db.get("Rumbling Baloth").unwrap(), Exile);
            seed(&mut g, c, "VOID", 1)
        }
        "experience" => {
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("EXPERIENCE"),
                delta: 3,
            })
            .unwrap();
        }
        "graveCommander" => {
            let c = g.create_card(A, db.get("Isamaru, Hound of Konda").unwrap(), Graveyard);
            g.seat.commanders.push((A, c));
        }
        "speed" => {
            g.seat.speed.insert(A, 4);
            if n == "Slick Imitator" {
                cast(&mut g, db, "Shock", vec![P(B)])
            }
        }
        "commander" => {
            g.seat.commanders.push((A, bear));
        }
        "face" => {
            let c = if matches!(n, "Aven Soulgazer" | "Smoke Teller" | "Lumbering Laundry") {
                foe
            } else {
                bear
            };
            modify(&mut g, c).form.face_down = true;
            modify(&mut g, c).form.manifested = true;
            g.refresh();
            if n == "Kaust, Eyes of the Glade" {
                attack(&mut g, &[bear])
            }
        }
        "block" => {
            attack(&mut g, &[id]);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, id)],
                },
            );
            settle(&mut g);
        }
        "attack" => {
            let cs = match n {
                "Dragonkin Berserker" | "Eradicator Valkyrie" | "Hope of Ghirapur" => vec![id],
                "Maze of Shadows" => vec![field(&g, A, "Dauthi Slayer")],
                "Minas Tirith" => vec![bear, auto],
                "Zareth San, the Trickster" => vec![auto],
                _ => vec![bear],
            };
            if n == "Trap Digger" {
                seed(&mut g, forest, "TRAP", 1)
            }
            attack(&mut g, &cs);
            match n {
                "Hexhaven Dueling Arena" | "Hope of Ghirapur" => {
                    until(&mut g, |h| h.step == Step::Main2 && quiet(h))
                }
                "Trap Runner" | "Zareth San, the Trickster" => {
                    until(&mut g, |h| h.step == Step::DeclareBlockers && quiet(h))
                }
                _ => (),
            }
        }
        "aura" => {
            let t = match n {
                "Genju of the Fields" => field(&g, A, "Plains"),
                "Tourach's Gate" => forest,
                _ => bear,
            };
            go(&mut g, Action::cast(id, vec![O(t)]));
            settle(&mut g);
            id = field(&g, A, n);
            if n == "Tourach's Gate" && p.index == 1 {
                attack(&mut g, &[bear]);
            }
        }
        "charm" => {
            cast(&mut g, db, "Holy Strength", vec![O(foe)]);
            settle(&mut g);
        }
        "holy" if p.index == 1 => {
            cast(&mut g, db, "Holy Strength", vec![O(id)]);
            settle(&mut g);
        }
        "holy" => until(&mut g, |h| {
            h.active == A && h.step == Step::Upkeep && quiet(h)
        }),
        "food" | "blood" | "treasure" => {
            let (ty, num) = match p.setup {
                "food" => ("Food", 2),
                "blood" => ("Blood", 13),
                _ => ("Treasure", 5),
            };
            let mut temp = Db::from_texts([format!("Name:Payment\nTypes:Artifact {ty}").as_str()]);
            for _ in 0..num {
                let c = g.create_card(A, temp.get("Payment").unwrap(), Battlefield);
                modify(&mut g, c).token = true;
            }
        }
        "equip" => {
            let c = g.create_card(A, db.get("Bonesplitter").unwrap(), Battlefield);
            modify(&mut g, c).attached_to = Some(id);
        }
        "equipToken" => {
            let c = g.create_card(A, db.get("Bonesplitter").unwrap(), Battlefield);
            modify(&mut g, c).token = true;
        }
        "populate" => {
            modify(&mut g, bear).token = true;
            seed(&mut g, auto, "P1P1", 1)
        }
        "death" | "left" | "mill" => {
            let (z, d, num) = match p.setup {
                "death" => (Battlefield, Graveyard, 5),
                "left" => (Graveyard, Exile, 3),
                _ => (Library, Graveyard, 1),
            };
            for _ in 0..num {
                let c = g.create_card(
                    A,
                    db.get(if z == Library {
                        "Forest"
                    } else {
                        "Runeclaw Bear"
                    })
                    .unwrap(),
                    z,
                );
                g.dev(DevOp::Move {
                    card: c,
                    zone: d,
                    bottom: false,
                })
                .unwrap();
                settle(&mut g);
            }
        }
        "life" => {
            cast(&mut g, db, "Revitalize", vec![]);
            settle(&mut g);
        }
        "bird" => {
            let c = g.create_card(A, db.get("Universal Automaton").unwrap(), Hand);
            g.dev(DevOp::Move {
                card: c,
                zone: Battlefield,
                bottom: false,
            })
            .unwrap();
            settle(&mut g);
        }
        "fountain" => {
            for c in g.battlefield.clone() {
                if g.obj(c).controller == A && g.card_view(c).power.is_some() {
                    modify(&mut g, c).tapped = true;
                }
            }
        }
        "side" => {
            g.create_card(A, db.get("Ulamog's Crusher").unwrap(), Sideboard);
            g.dev(DevOp::Mana {
                player: A,
                colors: vec![5],
                amount: 5,
            })
            .unwrap();
        }
        "dragon" => {
            g.mem
                .objs
                .entry(id)
                .or_default()
                .chosen_types
                .push("Dragon".into());
        }
        "chosen" => {
            g.mem
                .objs
                .entry(id)
                .or_default()
                .chosen_colors
                .push(mtg_engine::mana::Color::R);
        }
        "sticker" => {
            let mut page=Db::from_texts(["Name:Test Page\nManaCost:no cost\nTypes:Stickers\nK:StickerSheet:STK1\nSVar:STK1:Kind$ Name | Word$ Ancestral"]);
            g.set_sticker_sheets(A, vec![page.get("Test Page").unwrap()]);
        }
        "exile" | "castExile" | "foeExile" => {
            let c = g.create_card(
                if p.setup == "foeExile" { B } else { A },
                db.get(if p.setup == "castExile" {
                    "Shock"
                } else {
                    "Walking Corpse"
                })
                .unwrap(),
                Exile,
            );
            g.track.exiled_with.insert(c, id);
            if n != "Asmodeus the Archfiend" {
                g.mem.objs.entry(id).or_default().remembered.push(O(c));
                g.mem.objs.entry(id).or_default().imprinted.push(c);
            }
            if n == "Spinerock Knoll" {
                let ids = [
                    bear,
                    auto,
                    field(&g, A, "Memnite"),
                    field(&g, A, "Rumbling Baloth"),
                ];
                attack(&mut g, &ids);
                until(&mut g, |h| h.step == Step::Main2 && quiet(h));
            }
            if p.setup == "castExile" {
                cast(&mut g, db, "Shock", vec![P(B)])
            }
            if n == "Windbrisk Heights" {
                let m = field(&g, A, "Memnite");
                attack(&mut g, &[bear, auto, m])
            }
        }
        "conjure" => {
            let names = [
                "Muraganda Petroglyphs",
                "Goatnap",
                "Runeclaw Bear",
                "Forest",
                "Nettlecyst",
                "Verdant Dread",
                "Training Grounds",
                "Disenchant",
                "Black Lotus",
            ];
            let raw: Vec<_> = names.iter().filter_map(|s| db.script_text(s)).collect();
            let mut lib = Db::from_texts(raw.iter().map(String::as_str));
            lib.add_token_script("b_0_0_phyrexian_germ","Name:Phyrexian Germ Token\nManaCost:no cost\nTypes:Creature Phyrexian Germ\nPT:0/0\nColors:black");
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(lib)));
            if n == "Nettling Host" {
                g.dev(DevOp::PlayerCounters {
                    player: B,
                    kind: kind("POISON"),
                    delta: 3,
                })
                .unwrap();
            }
        }
        _ => (),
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
            for ty in ["Island", "Warrior", "Goat", "Coward"] {
                if h.characteristics(c).types.has_subtype(ty)
                    && !g.characteristics(c).types.has_subtype(ty)
                {
                    lines.push(format!("{} +{ty}", name(c)))
                }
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
    lines
        .join("|")
        .replace("Named(\"", "")
        .replace("\")", "")
        .replace(" []", "")
}
fn end(g: &mut Game, step: Step) {
    until(g, |h| h.step == step && quiet(h))
}
fn token_count(g: &Game, ty: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).token && g.obj(c).controller == A && g.characteristics(c).types.has_subtype(ty)
        })
        .count()
}
fn trigger_test(db: &mut Db, n: &str, initial: &Game, id: ObjectId, p: &Case, resolved: &Game) {
    if n == "Homeward Path" {
        return;
    }
    let mut g = initial.clone();
    let mut h = resolved.clone();
    let bear = field(&g, A, "Runeclaw Bear");
    let auto = field(&g, A, "Universal Automaton");
    let foe = field(&g, B, "Rumbling Baloth");
    match n {
        "Ajani, Adversary of Tyrants" if p.index == 2 => {
            end(&mut h, Step::End);
            assert_eq!(token_count(&h, "Cat"), 3)
        }
        "Ajani, the Greathearted" => assert!(has(&h, bear, Vigilance)),
        "Aphelia, Viper Whisperer"
        | "Ashnod, Flesh Mechanist"
        | "Otharri, Suns' Glory"
        | "Magda, Brazen Outlaw"
        | "Brutal Hordechief"
        | "Midnight Snack"
        | "Thorin, Company's Leader"
            if p.index == 0 =>
        {
            let a = match n {
                "Otharri, Suns' Glory" => field(&h, A, n),
                "Thorin, Company's Leader" | "Magda, Brazen Outlaw" => auto,
                "Midnight Snack" => bear,
                _ => id,
            };
            if n == "Otharri, Suns' Glory" {
                g = h.clone();
                until(&mut g, |x| {
                    x.turn > initial.turn && x.active == A && x.step == Step::Main1 && quiet(x)
                });
            }
            if n == "Aphelia, Viper Whisperer" {
                g = h.clone()
            }
            until(&mut g, |x| {
                matches!(x.pending(), Decision::DeclareAttackers { .. })
            });
            go(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(a, P(B))],
                },
            );
            for _ in 0..24 {
                if quiet(&g) {
                    break;
                }
                match g.pending() {
                    Decision::PickOptions {
                        purpose: Purpose::PayCost,
                        ..
                    } => go(&mut g, Action::yes(true)),
                    _ => answer(&mut g),
                }
            }
            assert!(quiet(&g));
            match n {
                "Aphelia, Viper Whisperer" => {
                    assert_eq!(token_count(&g, "Snake"), 1);
                    end(&mut g, Step::Main2);
                    assert!(g.player(B).life < 21)
                }
                "Ashnod, Flesh Mechanist" => assert_eq!(token_count(&g, "Powerstone"), 1),
                "Otharri, Suns' Glory" => assert_eq!(token_count(&g, "Rebel"), 1),
                "Magda, Brazen Outlaw" => assert_eq!(token_count(&g, "Treasure"), 6),
                "Brutal Hordechief" => assert_eq!((g.player(A).life, g.player(B).life), (41, 39)),
                "Midnight Snack" => {
                    end(&mut g, Step::End);
                    assert_eq!(token_count(&g, "Food"), 1)
                }
                _ => {
                    end(&mut g, Step::Main2);
                    assert_eq!(token_count(&g, "Treasure"), 2)
                }
            }
        }
        "Captain Benjamin Sisko" => {
            g.mem.turn.dilemmas.insert(A, 2);
            end(&mut g, Step::End);
            assert_eq!(token_count(&g, "Officer"), 2)
        }
        "Den of the Bugbear" if !p.mana => {
            attack(&mut h, &[id]);
            assert_eq!(token_count(&h, "Goblin"), 1)
        }
        "Ebony Fly" if !p.mana => {
            attack(&mut h, &[id, bear]);
            assert!(has(&h, bear, Flying))
        }
        "Faldorn, Dread Wolf Herald" => {
            let c = *h.player(A).exile.last().unwrap();
            go(
                &mut h,
                Action::PlayLand {
                    card: c,
                    back: false,
                },
            );
            settle(&mut h);
            assert_eq!(token_count(&h, "Wolf"), 1)
        }
        "Goblin Goliath" | "Pizza Face, Gastromancer" | "Sethron, Hurloon General" => {
            let (mut x, c) = fixture(db, n, "hand", |_| {});
            go(&mut x, Action::cast(c, vec![]));
            settle(&mut x);
            assert_eq!(
                token_count(
                    &x,
                    match n {
                        "Goblin Goliath" => "Goblin",
                        "Pizza Face, Gastromancer" => "Food",
                        _ => "Minotaur",
                    }
                ),
                1
            );
            if n == "Goblin Goliath" {
                cast(&mut h, db, "Shock", vec![P(B)]);
                settle(&mut h);
                assert_eq!(h.player(B).life, 36)
            }
        }
        "Howlsquad Heavy" | "Lagomos, Hand of Hatred" => {
            end(&mut g, Step::BeginCombat);
            assert_eq!(
                token_count(
                    &g,
                    if n == "Howlsquad Heavy" {
                        "Goblin"
                    } else {
                        "Elemental"
                    }
                ),
                1
            )
        }
        "Lunar Convocation" => {
            cast(&mut h, db, "Revitalize", vec![]);
            settle(&mut h);
            end(&mut h, Step::End);
            assert_eq!(token_count(&h, "Bat"), 1)
        }
        "Lyra, Tolarian Archangel" => {
            cast(&mut h, db, "Revitalize", vec![]);
            settle(&mut h);
            attack(&mut h, &[id]);
            end(&mut h, Step::End);
            assert_eq!(token_count(&h, "Angel"), 1)
        }
        "Quintorius, History Chaser" if p.index == 0 => {
            let c = g.player(A).graveyard[0];
            g.dev(DevOp::Move {
                card: c,
                zone: Exile,
                bottom: false,
            })
            .unwrap();
            settle(&mut g);
            assert_eq!(token_count(&g, "Spirit"), 1)
        }
        "Saheeli, Sublime Artificer" => {
            cast(&mut g, db, "Shock", vec![P(B)]);
            settle(&mut g);
            assert_eq!(token_count(&g, "Servo"), 1)
        }
        "Sekki, Seasons' Guide" => {
            let c = field(&h, A, n);
            cast(&mut h, db, "Shock", vec![O(c)]);
            settle(&mut h);
            assert_eq!(count(&h, c, "P1P1"), 6);
            assert_eq!(token_count(&h, "Spirit"), 2)
        }
        "Words of Wilding" | "Words of Worship" | "Words of Waste" => {
            cast(&mut h, db, "Revitalize", vec![]);
            settle(&mut h);
            match n {
                "Words of Wilding" => assert_eq!(token_count(&h, "Bear"), 1),
                "Words of Worship" => assert_eq!(h.player(A).life, 48),
                _ => assert_eq!(h.player(B).hand.len(), 3),
            }
        }
        "Marath, Will of the Wild" | "Potatoes" | "Survivor's Med Kit" => {
            let m = if n == "Marath, Will of the Wild" {
                2
            } else {
                1
            };
            let act = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Activate{choices:c,..}if c.modes==[m]&&c.x==p.x))
                .unwrap();
            go(&mut g, act);
            settle(&mut g);
            if m == 1 {
                assert_eq!(token_count(&g, "Food"), if n == "Potatoes" { 2 } else { 1 })
            } else {
                assert_eq!(token_count(&g, "Elemental"), 1);
                assert_eq!(count(&g, id, "P1P1"), 1)
            }
        }
        "Bloodsprout Talisman" => {
            let c = *h
                .player(A)
                .hand
                .iter()
                .find(|&&c| h.obj(c).card.name == "Walking Corpse")
                .unwrap();
            let ev = h.submit(A, Action::cast(c, vec![])).unwrap();
            assert_eq!(
                ev.iter()
                    .filter(|e| matches!(e, Event::Tapped { .. }))
                    .count(),
                1
            );
        }
        "Death Kiss" => {
            let sc = json!({"name":"third seat","players":[{"battlefield":[n],"library":["Forest"]},{"battlefield":["Runeclaw Bear"],"library":["Forest"]},{"library":["Forest"]}],"start":{"turn":5,"active":1,"phase":"main1"}});
            let mut q =
                mtg_engine::scenario::build(db, &serde_json::from_value(sc).unwrap()).unwrap();
            let c = field(&q, B, "Runeclaw Bear");
            until(&mut q, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            go(
                &mut q,
                Action::DeclareAttackers {
                    attackers: vec![(c, P(PlayerId(2)))],
                },
            );
            settle(&mut q);
            assert_eq!(pt(&q, c), (4, 2));
        }
        "Lochmere Serpent"
        | "Reflection Net"
        | "Rhys, the Evermore"
        | "Spiked Pit Trap"
        | "Zareth San, the Trickster"
            if p.index == 0 =>
        {
            let (mut q, c) = fixture(db, n, "hand", |_| {});
            until(&mut q, |s| {
                s.active == B && s.step == Step::Main1 && s.priority == Some(A) && quiet(s)
            });
            go(&mut q, Action::cast(c, vec![]));
            settle(&mut q);
            field(&q, A, n);
        }
        "Healer's Headdress" | "Iron Man Armor" | "Shadowspear" => {
            let equip = activate(&g, id, 1, Some(O(bear)), 0);
            assert_eq!(equip.after.obj(id).attached_to, Some(bear));
            assert_eq!(
                pt(&equip.after, bear),
                match n {
                    "Shadowspear" => (3, 3),
                    "Iron Man Armor" => (4, 3),
                    _ => (2, 4),
                }
            );
        }
        "Mechtitan Core" | "Rangers' Refueler" | "The Fire Nation Drill" => {
            let crew = activate(&g, id, 1, None, 0);
            assert!(crew
                .after
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
            assert_eq!(
                pt(&crew.after, id),
                match n {
                    "Mechtitan Core" => (2, 4),
                    "Rangers' Refueler" => (3, 3),
                    _ => (6, 3),
                }
            );
        }
        "Crown of Convergence" => {
            assert_eq!(pt(&g, bear), (3, 3));
            assert_eq!(pt(&h, bear), (2, 2));
        }
        "Heroes' Podium" => {
            let c = g.create_card(A, db.get("Isamaru, Hound of Konda").unwrap(), Battlefield);
            g.create_card(A, db.get("Griselbrand").unwrap(), Battlefield);
            g.refresh();
            assert_eq!(pt(&g, c), (3, 3));
        }
        "Ixidor, Reality Sculptor" => {
            assert_eq!(pt(&g, bear), (3, 3));
            assert_eq!(pt(&h, bear), (2, 2));
        }
        "Earthen Ally" => assert_eq!(pt(&g, id), (1, 2)),
        "Gideon Blackblade" => {
            assert_eq!(pt(&g, id), (4, 4));
            assert!(has(&g, id, Indestructible))
        }
        "Hearthhull, the Worldseed" => {
            assert!(has(&g, id, Flying));
            assert!(has(&g, id, Haste));
            assert!(has(&g, id, Vigilance));
        }
        "Masked Bandits" => {
            let exile = moved(&h, id, Exile);
            let land = field(&h, A, "Forest");
            let options = h.legal_mana_actions(A, &|c| c == land);
            assert!(options.len() >= 4, "{options:?}");
            let a = h
                .legal_actions_of_card(A, exile)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("play permission");
            go(&mut h, a);
            settle(&mut h);
            field(&h, A, n);
        }
        "Nylea, Keen-Eyed" => {
            assert!(!g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
        }
        "Rex, Cyber-Hound" => {
            let z = activate(&h, id, 1, None, 0);
            z.body(id, 1, 0);
        }
        "Sorin, Vengeful Bloodlord" => assert!(has(&g, bear, Lifelink)),
        "Adaptive Training Post" => {
            cast(&mut h, db, "Shock", vec![P(B)]);
            settle(&mut h);
            assert_eq!(h.player(A).life + h.player(B).life, 76);
        }

        "Blood Hustler" => assert_eq!(count(&h, id, "P1P1"), 1),
        "Grimgrin, Corpse-Born" => {
            attack(&mut h, &[id]);
            assert_eq!(count(&h, id, "P1P1"), 2)
        }
        "Water Weird" => {
            let c = g.create_card(A, db.get("Memnite").unwrap(), Library);
            g.refresh();
            attack(&mut g, &[id]);
            end(&mut g, Step::Main2);
            assert_eq!(count(&g, id, "P1P1"), 1);
            assert_eq!(g.player(A).library.last(), Some(&c));
        }
        "Wandertale Mentor" => {
            cast(&mut g, db, "Rumbling Baloth", vec![]);
            settle(&mut g);
            assert_eq!(count(&g, id, "P1P1"), 1)
        }
        "Ground Pounder" => {
            assert!(has(&h, id, Trample));
            end(&mut h, Step::Upkeep);
            assert!(!has(&h, id, Trample))
        }
        "Boldwyr Intimidator" if p.index == 0 => {
            let mut q = activate(&g, id, 0, Some(O(foe)), 0).after;
            q = activate(&q, id, 1, Some(O(bear)), 0).after;
            assert!(!q.can_block(foe, bear))
        }
        "Departed Deckhand" => {
            assert!(!g.can_block(foe, id));
            assert!(!h.can_block(foe, field(&h, A, "Rumbling Baloth")))
        }
        "Cryptic Coat" => {
            let (mut q, c) = fixture(db, n, "hand", |_| {});
            go(&mut q, Action::cast(c, vec![]));
            settle(&mut q);
            let host = q.obj(field(&q, A, n)).attached_to.unwrap();
            assert!(!q.can_block(field(&q, B, "Rumbling Baloth"), host))
        }
        "Sash and Waistcoat, Unmen" => {
            let c = *h
                .battlefield
                .iter()
                .find(|&&c| h.obj(c).form.face_down)
                .unwrap();
            until(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1 && quiet(s)
            });
            attack(&mut h, &[c]);
            assert!(!h.can_block(foe, c))
        }
        "Writ of Passage" => {
            end(&mut g, Step::Main1);
            cast(&mut g, db, n, vec![O(bear)]);
            settle(&mut g);
            attack(&mut g, &[bear]);
            assert!(!g.can_block(foe, bear))
        }
        "Runadi, Behemoth Caller" => assert!(has(&g, bear, Haste)),
        "Commander Mustard" => assert!(has(&g, auto, Trample) && has(&g, auto, Haste)),
        "Warden of the Wall" => {
            until(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(pt(&h, id), (2, 3));
            assert!(has(&h, id, Flying))
        }
        "Quicksilver Elemental" => {
            let b = activate(&h, id, 1, None, 0);
            b.body(id, 1, 0)
        }
        "Higure, the Still Wind" => {
            let c = g.create_card(A, db.get("Universal Automaton").unwrap(), Library);
            g.refresh();
            attack(&mut g, &[id]);
            end(&mut g, Step::Main2);
            assert_eq!(g.obj(c).moved_to.map(|j| g.obj(j).zone), Some(Hand));
        }
        "Asmoranomardicadaistinaculdacar" | "Ranger-Captain of Eos" | "Warp Speed"
            if p.index == 0 =>
        {
            let target = match n {
                "Asmoranomardicadaistinaculdacar" => "The Underworld Cookbook",
                "Warp Speed" => "Island",
                _ => "Memnite",
            };
            let (mut q, c) = fixture(db, n, "hand", |f| {
                f["players"][0]["library"] = json!([target])
            });
            q.dev(DevOp::Move {
                card: c,
                zone: Battlefield,
                bottom: false,
            })
            .unwrap();
            settle(&mut q);
            assert!(
                q.player(A).library.is_empty()
                    && q.player(A)
                        .hand
                        .iter()
                        .any(|&j| q.obj(j).card.name == target)
            );
        }
        _ => (),
    }
}

fn run(db: &mut Db, n: &str, p: &Case) -> String {
    let (g, id) = setup(db, n, p);
    let acts = if p.mana {
        g.legal_mana_actions(A, &|c| c == id)
    } else {
        g.legal_actions_of_card(A, id)
    };
    let act = acts
        .iter()
        .filter(|a| match a {
            Action::Activate {
                source,
                index,
                choices: c,
            } => {
                (n != "Urborg" || c.modes == [0])
                    && (!matches!(
                        n,
                        "Marjhan"
                            | "Corpse Harvester"
                            | "Eradicator Valkyrie"
                            | "The Crafter"
                            | "Tomb Tyrant"
                    ) || !c.sacrifice.contains(&id))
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
    let mut events = h.submit(A, act.clone()).unwrap();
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
            Decision::PickTargets { options, .. }
                if n == "Emissary of Grudges" && options.contains(&P(B)) =>
            {
                Action::PickTargets {
                    targets: vec![P(B)],
                }
            }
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
                name: if n == "Garth One-Eye" {
                    "Black Lotus"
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
        assert!(paid_sac, "{n} failed to sacrifice the selected permanent")
    }

    if n == "Teferi, Timebender" && p.index == 2 {
        until(&mut h, |x| x.turn > g.turn && x.step == Step::Upkeep);
    }
    if p.setup == "ptSticker" || n == "Torchling" && p.index == 1 {
        let a = if p.setup == "ptSticker" {
            field(&h, A, "Runeclaw Bear")
        } else {
            id
        };
        let b = field(&h, B, "Memnite");
        attack(&mut h, &[a]);
        until(&mut h, |x| {
            matches!(x.pending(), Decision::DeclareBlockers { .. })
        });
        if let Decision::DeclareBlockers {
            candidates,
            attackers,
            ..
        } = h.pending()
        {
            assert!(h.required_blocks(&candidates, &attackers).contains(&(b, a)));
            return "required block".into();
        }
    }
    if n == "Commander Mustard" {
        attack(&mut h, &[id]);
        assert_eq!(h.player(B).life, paid.player(B).life - 1);
        return "Soldier attack deals 1".into();
    }
    if n == "Dauthi Voidwalker" {
        let c = *h.player(B).exile.last().unwrap();
        let a = h
            .legal_actions_of_card(A, c)
            .into_iter()
            .find(|v| matches!(v, Action::Cast { .. }))
            .unwrap();
        go(&mut h, a);
        settle(&mut h);
        assert_eq!(h.obj(moved(&h, c, Gone)).owner, B);
        field(&h, A, "Rumbling Baloth");
        return "cast from opponent exile".into();
    }
    if n == "Rex, Cyber-Hound" {
        let c = *h.player(B).exile.last().unwrap();
        assert_eq!(count(&h, c, "BRAIN"), 1);
    }
    trigger_test(db, n, &g, id, p, &h);
    delta(paid, &h, id, &events)
}
pub(crate) fn check(_g: Game, row: &Value, db: &mut Db) {
    let n = row["name"].as_str().unwrap();
    if n == "Kjeldoran Outpost" {
        for has_plains in [true, false] {
            let mut spec = row["fixture"].clone();
            if !has_plains {
                spec["players"][0]["battlefield"].as_array_mut().unwrap().retain(|c|c!="Plains");
            }
            let mut g = mtg_engine::scenario::build(db,&serde_json::from_value(spec).unwrap()).unwrap();
            let land = g.player(A).hand[0];
            go(&mut g, Action::PlayLand{card:land,back:false});
            for _ in 0..12 {
                if quiet(&g){break;}
                match g.pending() {
                    Decision::PickOptions{purpose:Purpose::Optional,..} => go(&mut g,Action::yes(true)),
                    Decision::PickCards{options,..} if has_plains && options.iter().any(|&o|g.obj(o).card.name=="Plains") => {
                        let c=options.into_iter().find(|&o|g.obj(o).card.name=="Plains").unwrap();
                        go(&mut g,Action::PickCards{cards:vec![c]});
                    },
                    _ => answer(&mut g),
                }
            }
            assert!(quiet(&g));
            assert_eq!(g.battlefield.iter().any(|&o|g.obj(o).card.name==n),has_plains);
            assert!(g.player(A).graveyard.iter().any(|&o|g.obj(o).card.name==if has_plains{"Plains"}else{n}));
        }
    }
    for (j, p) in plan(n).iter().enumerate() {
        assert!(!p.expected.is_empty());
        assert_eq!(
            run(db, n, p),
            p.expected,
            "{n}, printed activation {}",
            j + 1
        );
    }
}
