// Command-zone dungeons have rules and art, but aren't printed deck cards.
// Order these rows by the published card text (not by SA's traversal order).
// Unity maps an English room to the matching row of the active locale.
use mtg_engine::{Game, ObjectId, PlayerId, Zone};
use serde_json::{json, Value};

pub(crate) struct Map {
    name: &'static str,
    title: &'static str,
    key: &'static str,
    rooms: &'static [(&'static str, &'static str, &'static str)],
}

const MAPS: &[Map] = &[
    Map {
        name: "Lost Mine of Phandelver", title: "凡戴尔的失落矿坑", key: "TAFR/21",
        rooms: &[
            ("Cave Entrance", "Scry 1.", "洞穴入口 · 占卜1。"),
            ("Goblin Lair", "Create a 1/1 red Goblin.", "哥布林巢穴 · 派出一个1/1红色鬼怪衍生生物。"),
            ("Mine Tunnels", "Create a Treasure.", "矿坑隧道 · 派出一个珍宝衍生物。"),
            ("Storeroom", "Put a +1/+1 counter on target creature.", "储物房间 · 在目标生物上放置一个+1/+1指示物。"),
            ("Dark Pool", "Each opponent loses 1 life. You gain 1 life.", "黑暗之池 · 每位对手各失去1点生命，你获得1点生命。"),
            ("Fungi Cavern", "Target creature gets -4/-0 until your next turn.", "真菌洞窟 · 目标生物得-4/-0直到你的下一个回合。"),
            ("Temple of Dumathoin", "Draw a card.", "杜马松神殿 · 抓一张牌。"),
        ],
    },
    Map {
        name: "Dungeon of the Mad Mage", title: "疯法师的地城", key: "TAFR/20",
        rooms: &[
            ("Yawning Portal", "Gain 1 life.", "哈欠大门 · 你获得1点生命。"),
            ("Dungeon Level", "Scry 1.", "地城之阶 · 占卜1。"),
            ("Goblin Bazaar", "Create a Treasure.", "哥布林市集 · 派出一个珍宝衍生物。"),
            ("Twisted Caverns", "Target creature can't attack until your next turn.", "扭曲洞窟 · 目标生物直到你的下一个回合不能攻击。"),
            ("Lost Level", "Scry 2.", "失落之阶 · 占卜2。"),
            ("Runestone Caverns", "Exile your top two cards. You may play them.", "符文石洞窟 · 放逐你牌库顶的两张牌。你可以使用这些牌。"),
            ("Muiral's Graveyard", "Create two 1/1 black Skeletons.", "穆拉的坟墓 · 派出两个1/1黑色骷髅妖衍生生物。"),
            ("Deep Mines", "Scry 3.", "深邃矿井 · 占卜3。"),
            ("Mad Wizard's Lair", "Draw three cards and reveal them. You may cast one without paying its mana cost.", "疯狂法师巢穴 · 抓三张牌并展示之。你可以施放其中一张，且不支付其法术力费用。"),
        ],
    },
    Map {
        name: "Tomb of Annihilation", title: "湮灭之墓", key: "TAFR/22",
        rooms: &[
            ("Trapped Entry", "Each player loses 1 life.", "设陷入口 · 每位牌手各失去1点生命。"),
            ("Veils of Fear", "Each player discards a card or loses 2 life.", "恐惧帘幕 · 每位牌手各弃一张牌，否则失去2点生命。"),
            ("Sandfall Cell", "Each player sacrifices a creature, artifact or land or loses 2 life.", "落砂牢笼 · 每位牌手各牺牲一个生物、神器或地，否则失去2点生命。"),
            ("Oubliette", "Discard a card. Sacrifice a creature, an artifact and a land.", "囚禁密牢 · 弃一张牌，再牺牲一个生物、一个神器和一个地。"),
            ("Cradle of the Death God", "Create The Atropal, a legendary 4/4 black God Horror with deathtouch.", "死神摇篮 · 派出传奇衍生生物萎缩者，其为4/4黑色神／惊惧兽，且具死触异能。"),
        ],
    },
    Map {
        name: "Undercity", title: "地底城域", key: "TCLB/20",
        rooms: &[
            ("Secret Entrance", "Find a basic land in your library, reveal it, put it into your hand and shuffle.", "秘密入口 · 搜寻一张基本地牌，展示并置于手上，然后洗牌。"),
            ("Forge", "Put two +1/+1 counters on target creature.", "熔锻炉 · 在目标生物上放置两个+1/+1指示物。"),
            ("Lost Well", "Scry 2.", "失落井 · 占卜2。"),
            ("Trap!", "Target player loses 5 life.", "陷阱！ · 目标牌手失去5点生命。"),
            ("Arena", "Goad target creature.", "斗技场 · 煽惑目标生物。"),
            ("Stash", "Create a Treasure.", "藏宝窖 · 派出一个珍宝衍生物。"),
            ("Archives", "Draw a card.", "图书库 · 抓一张牌。"),
            ("Catacombs", "Create a 4/1 black Skeleton with menace.", "古陵墓 · 派出一个4/1黑色骷髅妖衍生生物，且具威慑异能。"),
            ("Throne of the Dead Three", "Reveal your top ten cards. Put a creature from them onto the battlefield with three +1/+1 counters. It gains hexproof until your next turn. Then shuffle.", "死亡三神王座 · 展示你牌库顶的十张牌。将其中一张生物牌放进战场并放置三个+1/+1指示物。它获得辟邪异能直到你的下一个回合。然后洗牌。"),
        ],
    },
];

fn by_name(name: &str) -> Option<&'static Map> {
    MAPS.iter().find(|map| map.name == name)
}

pub(crate) fn title(name: &str) -> Option<&'static str> {
    by_name(name).map(|map| map.title)
}

pub(crate) fn identify(g: &Game, id: ObjectId) -> Option<&'static Map> {
    let obj = g.obj(id);
    if !matches!(obj.zone, Zone::Command | Zone::Gone) || obj.def.seat.rooms.is_empty() {
        return None;
    }
    by_name(&obj.card.name)
}

pub(crate) fn option_face(name: &str, seat: PlayerId) -> Result<Value, String> {
    let (index, map) = MAPS.iter().enumerate().find(|(_, m)| m.name == name && name != "Undercity")
        .ok_or_else(|| "深入地城的可选地图有误".to_string())?;
    // Non-actionable preview ID. The option ID, not this face, selects the map.
    Ok(map.face(1_800_000_000 + index as u32, seat, ""))
}

pub(crate) fn current(g: &Game, id: ObjectId) -> Option<&str> {
    let run = g.seat.dungeons.values().find(|d| d.dungeon == id)?;
    Some(&g.obj(id).def.seat.rooms.get(run.room)?.name)
}

pub(crate) fn description(g: &Game, id: ObjectId) -> Option<&'static str> {
    let map = identify(g, id)?;
    let room = current(g, id)?;
    map.rooms.iter().find(|r| r.0 == room).map(|r| r.2)
}

pub(crate) fn room_option(name: &str, room: &str) -> Result<String, String> {
    let (title, en, _) = by_name(name).and_then(|m| m.rooms.iter().find(|r| r.0 == room))
        .ok_or_else(|| "未识别的地城房间".to_string())?;
    Ok(format!("{title} — {en}"))
}

pub(crate) fn marker(g: &Game, id: ObjectId) -> Option<Value> {
    let map = identify(g, id)?;
    Some(map.face(id.0 + 1, g.obj(id).owner, current(g, id).unwrap_or_default()))
}

impl Map {
    fn face(&self, id: u32, owner: PlayerId, room: &str) -> Value {
        let mut text = self.rooms.iter().map(|(name, en, _)| format!("{name} — {en}")).collect::<Vec<_>>();
        if self.name == "Undercity" {
            text.insert(0, "Enter this dungeon only by venturing into Undercity.".into());
        }
        let rules = text.join("\n");
        json!({"id":id, "name":self.name, "originalName":self.name, "zone":"Command",
            "ownerSeat":owner.0+1, "controllerSeat":owner.0+1, "printingKey":self.key,
            "effectMarker":true, "markerKind":"dungeon", "helperArtName":self.name,
            "currentType":"Dungeon", "originalType":"Dungeon", "dungeonRoom":room,
            "currentRules":rules, "originalRules":rules})
    }
}
