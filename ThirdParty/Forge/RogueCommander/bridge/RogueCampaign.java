package mtgb.bridge;

import com.google.gson.JsonObject;
import forge.StaticData;
import forge.deck.*;
import forge.game.*;
import forge.game.player.RegisteredPlayer;
import forge.gui.interfaces.*;
import forge.gamemodes.rogue.*;
import forge.gamemodes.rogue.effect.*;
import forge.gamemodes.rogue.flow.*;
import forge.gamemodes.rogue.npc.NPCContext;
import forge.gamemodes.rogue.path.*;
import forge.item.PaperCard;
import java.lang.reflect.Proxy;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.CompletableFuture;
import java.util.function.Function;

public final class RogueCampaign implements ForgeBridge.Campaign, RogueDecisions {
    private final RogueText text;
    private final RogueFlow flow = new RogueFlow(this);
    private List<RogueDeck> menuDecks;
    private RogueMatch battle;
    private int sequence;
    private final java.util.concurrent.locks.ReentrantLock questions=new java.util.concurrent.locks.ReentrantLock(true);
    private CompletableFuture<Reply> waiting;
    private record Control(String kind,String key,int count,int limit,int cost,boolean active) { }
    private record Row(String title,String detail,boolean disabled,String cardName,Control control,String manaCost,String typeLine) {
        Row(String title,String detail,boolean disabled,String cardName,Control control){this(title,detail,disabled,cardName,control,null,null);}
        Row(String title,String detail,boolean disabled,String cardName){this(title,detail,disabled,cardName,null);}
        Row(String title,String detail,boolean disabled){this(title,detail,disabled,"");}
    }
    private Row command(String kind,String title,String detail,boolean disabled){
        return new Row(title,detail,disabled,"",new Control(kind,kind,0,0,0,false));
    }
    private record Reply(List<Integer> selected,boolean reroll) { }

    public static void main(String[] args) throws Exception {
        Path dir=Files.createDirectories(Path.of(System.getProperty("mtgb.rogue.save")));
        try(var file=FileChannel.open(dir.resolve("session.lock"), StandardOpenOption.CREATE,StandardOpenOption.WRITE);var lock=file.tryLock()){
            if(lock==null)throw new IllegalStateException("此远征存档已在其他窗口打开。");
            // A saved run may contain any printing. A new roster needs only its presets.
            var saves=RogueIO.getRogueFiles();
            System.setProperty("mtgb.bridge.lazyCatalog",Boolean.toString(saves!=null && saves.length==0));
            var translations=CompletableFuture.supplyAsync(()->{
                try { return new RogueText(Path.of(args[0])); }
                catch(Exception e){ throw new java.util.concurrent.CompletionException(e); }
            });
            // RogueFlow initializes only after FModel and GuiBase have been initialized by the bridge.
            ForgeBridge.campaign=new ForgeBridge.Campaign(){
                RogueCampaign target;
                public List<RegisteredPlayer> prepare() throws Exception {
                    target=new RogueCampaign(translations.get());return target.prepare();
                }
                public GameRules rules(){return target.rules();}
                public void answer(JsonObject q){if(target!=null)target.answer(q);}
                public void notice(String title,String body){if(target!=null)target.notice(title,body);}
                public void afterBattle(Game game){target.afterBattle(game);}
            };
            ForgeBridge.run(args,null);
            // Forge runs the game on its own executor. Retain the profile lock for its lifetime.
            new java.util.concurrent.CountDownLatch(1).await();
        }
    }
    RogueCampaign(RogueText translations) { text=translations; }
    private Row row(String label,String detail){return new Row(text.tr(label),text.tr(detail),false);}
    private Row card(PaperCard c){return card(c,false,null);}
    private Row card(PaperCard c,boolean disabled,Control control){
        var rules=c.getRules();
        var front=rules.getMainPart().getManaCost();
        String cost=front.isNoCost()?"":front.toString();
        String type=text.type(rules.getMainPart());
        var other=rules.getOtherPart();
        if(other!=null){
            if(!other.getManaCost().isNoCost())cost+=(cost.isEmpty()?"":" / ")+other.getManaCost();
            String otherType=text.type(other);
            if(!type.equals(otherType))type+=" // "+otherType;
        }
        return new Row(text.tr(c.getName()),text.rules(c),disabled,c.getName(),control,cost,type);
    }
    private Row effect(RogueEffect e){
        var c=e.getEffectCard();
        return c==null?row(e.getDisplayName(),e.getDescription())
            :new Row(text.tr(e.getDisplayName()),text.rules(c),false,c.getName());
    }
    private Reply ask(String title,String body,List<Row> rows,int min,int max,String reroll){
        return ask(title,body,rows,min,max,reroll,"",null);
    }
    private Reply ask(String title,String body,List<Row> rows,int min,int max,String reroll,String layout,List<Map<String,Object>> map){
        questions.lock();
        try {return waitForChoice(title,body,rows,min,max,reroll,layout,map);}
        finally {questions.unlock();}
    }
    private Reply waitForChoice(String title,String body,List<Row> rows,int min,int max,String reroll,String layout,List<Map<String,Object>> map){
        for(;;){
            CompletableFuture<Reply> future;
            synchronized(this){
                future=waiting=new CompletableFuture<>();var msg=ForgeBridge.envelope("rogue");
                var page=new LinkedHashMap<String,Object>();
                page.putAll(Map.of("seq",++sequence,"title",text.tr(title),"body",text.tr(body),"rows",rows,"min",min,"max",max,"reroll",text.tr(reroll)));
                if(map!=null)page.put("map",map);
                if("market".equals(layout))page.put("gold",flow.run().getCurrentGold());
                if(!layout.isEmpty())page.put("layout",layout);
                msg.put("rogue",page);
                ForgeBridge.send(msg);
            }
            Reply r=future.join();
            if(r.reroll && reroll!=null)return r;
            if(!r.reroll && r.selected.size()>=min && r.selected.size()<=max &&
                r.selected.stream().distinct().count()==r.selected.size() &&
                r.selected.stream().allMatch(i->i>=0 && i<rows.size() && !rows.get(i).disabled))return r;
        }
    }
    public synchronized void answer(JsonObject q){
        if(waiting==null || !q.has("seq") || q.get("seq").getAsInt()!=sequence)return;
        List<Integer> ids=new ArrayList<>();
        if(q.has("selected") && q.get("selected").isJsonArray())q.getAsJsonArray("selected").forEach(i->ids.add(i.getAsInt()));
        waiting.complete(new Reply(ids,q.has("reroll")&&q.get("reroll").getAsBoolean()));
    }
    private int one(String title,String body,List<Row> rows){return ask(title,body,rows,1,1,null).selected.get(0);}
    public void showMessage(String title,String message){ask(title,message,List.of(),0,0,null);}
    public void notice(String title,String message){showMessage(title,message);}
    private boolean yes(String title,String message){return one(title,message,List.of(row("返回",""),row("确认","")))==1;}
    private static void loadPresetAliases() throws java.io.IOException {
        Set<String> requested=new TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        Path presets=Path.of(forge.localinstance.properties.ForgeConstants.RES_DIR,"rogue","commanders");
        try(var files=Files.newDirectoryStream(presets,"*.dck")){
            for(var file:files){
                var sections=forge.util.FileSection.parseSections(forge.util.FileUtil.readFile(file.toFile()));
                for(var section:sections.entrySet()){
                    if(DeckSection.smartValueOf(section.getKey())==null)continue;
                    for(var request:CardPool.processCardList(section.getValue()))
                        requested.add(forge.card.CardDb.CardRequest.fromString(request.getLeft()).cardName);
                }
            }
        }
        // Alternate printed names live in edition metadata, outside the script-name index.
        var db=StaticData.instance();
        for(var edition:db.getEditions())for(var entry:edition.getAllCardsInSet()){
            var alias=entry.getFlavorName();
            if(alias!=null && requested.contains(alias))db.getCommonCards().getCard(entry.name());
        }
    }
    public List<RegisteredPlayer> prepare() throws java.io.IOException {
        if(Boolean.getBoolean("mtgb.bridge.lazyCatalog"))loadPresetAliases();
        flow.load();if(flow.run()==null)flow.betweenRuns();
        while(battle==null){
            if(flow.run()==null){start();continue;}
            RogueRun run=flow.run();run.getRunTimer().start();run.getPath().revealVisible(run);
            var current=run.getCurrentNode();
            var ids=run.getPath().getVisibleNodesInCurrentRow(current.getRowIndex(),flow.pathContext());
            var rows=new ArrayList<Row>();
            for(int id:ids)rows.add(node(run,run.getPath().getNode(id)));
            int actions=rows.size();
            rows.add(row("整理牌组","查看主牌、增添基本地或花费移除点数。"));
            var reroll=flow.reroll();
            String rerollInfo=reroll.enabled()?text.tr(reroll.reason()):reroll.left()==0?"当前无可用次数":"没有可替换的时空";
            rows.add(new Row("重选时空 · "+reroll.left(),rerollInfo,!reroll.enabled()));
            rows.add(row("远征状态","查看生效的特质、伤势与随行牌。"));
            rows.add(row("放弃本次远征","已解锁的跨局成长会保留。"));
            String status=text.tr(run.getCommanderDisplay().name())+"   ·   生命 "+run.getCurrentLife()+" / "+run.getMaxLife()+"   ·   金币 "+run.getCurrentGold();
            int i=ask("远征路线 · 第 "+(current.getRowIndex()+1)+" 层",status,rows,1,1,null,"route",mapNodes(run,ids)).selected.get(0);
            if(i<actions){flow.select(ids.get(i));flow.enter();}
            else switch(i-actions){
                case 0 -> edit(run);
                case 1 -> flow.rerollPlane();
                case 2 -> traits(run);
                case 3 -> {if(ask("放弃本次远征？","放弃后，本次路线和牌组将结束，已解锁的跨局成长会保留。",
                        List.of(row("继续远征",""),row("放弃远征","")),1,1,null,"abandon",null).selected.get(0)==1){flow.abandon();flow.betweenRuns();}}
            }
        }
        var players=battle.players();
        for(int i=0;i<players.size();i++){
            var p=players.get(i);var old=p.getPlayer();String name=text.tr(old.getName());
            forge.LobbyPlayer replacement=i==0?new ForgeBridge.BridgePlayer(name):new ForgeBridge.BridgeAiPlayer(name);
            replacement.setAvatarIndex(old.getAvatarIndex());replacement.setSleeveIndex(old.getSleeveIndex());p.setPlayer(replacement);
        }
        var opening=ForgeBridge.envelope("rogue-start");
        opening.put("opponent",text.tr(battle.node().getRoguePlanebound().planeboundName()));
        ForgeBridge.send(opening);
        return players;
    }
    private Row node(RogueRun run,RoguePathNode n){
        if(run.getPath().isFaceDown(run,n))return row("未知地点","");
        if(n instanceof NodePlanebound p){
            String rank=switch(p.getPlaneboundType()){case BOSS -> "首领 · ";case ELITE -> "精英 · ";default -> "";};
            return row(rank+text.tr(p.getRoguePlanebound().planeName()),p.getRoguePlanebound().planeboundName());
        }
        return row(switch(n.getType()){case CHEST->"宝箱";case EVENT->"事件";case BAZAAR->"集市";case SANCTUM->"圣所";default->"时空守卫";},"");
    }
    private List<Map<String,Object>> mapNodes(RogueRun run,List<Integer> reach){
        var path=run.getPath();
        var nodes=new ArrayList<Map<String,Object>>();
        for(int i=0;i<path.getNodeCount();i++){
            var n=path.getNode(i);
            boolean hidden=path.isFaceDown(run,n);
            var plane=!hidden && n instanceof NodePlanebound p?p:null;
            String kind=hidden?"hidden":plane==null?n.getType().name():plane.getPlaneboundType().name();
            var guardian=new LinkedHashMap<String,Object>();
            if(plane!=null){
                String name=plane.getRoguePlanebound().planeboundName();
                guardian.put("cardName",name);
                guardian.put("title",text.tr(name));
                guardian.put("detail",text.printedRules(name));
                guardian.put("life",plane.getPlaneboundLife(path.countPlaneboundRowsUpTo(n.getRowIndex())));
            }
            nodes.add(Map.of("row",n.getRowIndex(),"column",n.getColumnIndex(),"title",node(run,n).title(),
                "kind",kind,"planeArt",plane==null?"":plane.getRoguePlanebound().planeName(),
                "guardian",guardian,
                "neighbors",path.getReachableNodeIndices(i),"completed",n.isCompleted(),
                "available",reach.contains(i),"choice",reach.indexOf(i)));
        }
        return nodes;
    }
    private void traits(RogueRun run){
        List<String> lines=new ArrayList<>();
        for(var list:List.of(run.getActiveAetherEffects(),run.getActiveEventEffects(),run.getActiveChestEffects(),
            run.getActiveWoundEffects(),run.getActiveWrathfulEffects(),run.getActiveCursedEffects(),run.getActiveNPCEffects(),run.getActiveCustomRunModifications())){
            for(var e:list){var description=effect(e);lines.add(description.title()+"　"+description.detail());}
        }
        for(var c:run.getCarryCards())lines.add(text.tr(c.toPaperCard().getName()));
        showMessage("远征状态",lines.isEmpty()?"当前没有特质或随行牌。":String.join("\n\n",lines));
    }
    private void start(){
        var progress=RogueMetaProgress.getInstance();
        if(menuDecks==null)menuDecks=RogueConfig.loadRogueDecks();
        var decks=menuDecks;
        decks.sort(Comparator.comparing((RogueDeck d)->!d.isUnlocked())
                .thenComparing(RogueDeck::isExperimental).thenComparing(RogueDeck::getName));
        var rows=new ArrayList<Row>();
        for(var d:decks){
            String name=d.getCommanderCardName();
            String info=text.tr(d.isUnlocked()?d.getDescription():d.getUnlockDescription());
            String rules=text.printedRules(name);
            rows.add(new Row(text.tr(name),rules.isBlank()?info:info+"\n\n"+rules,!d.isUnlocked(),name));
        }
        if(RogueStart.tabsUnlocked(progress)){
            rows.add(row("以太工坊","管理跨局成长与以太装置。"));
            rows.add(row("远征记录","回顾历次远征。"));rows.add(row("远征图鉴","查看已发现的牌、特质和故事。"));
        }
        int i=ask("指挥官远征","选择本次远征的指挥官",rows,1,1,null,"commanders",null).selected.get(0);
        if(i==decks.size()){growth(progress);return;}
        if(i==decks.size()+1){
            var history=progress.getRunHistory();var entries=history.stream().map(h->row(text.tr(h.getCommanderName())+"　"+text.tr(h.getShownOutcome()),h.getFormattedRunTime()+"　"+text.tr(h.getOutcomeDetail()))).toList();
            browse("远征记录",entries);return;
        }
        if(i==decks.size()+2){codex(progress);return;}
        var deck=decks.get(i);
        Set<CustomRunModification> mods=Set.of();int level=0;
        while(true){
            List<Row> settings=new ArrayList<>();
            settings.add(new Row("开始远征",text.tr(deck.getThemeDescription()),false,deck.getCommanderCardName()));
            String previewTitle=mods.isEmpty()?"起始牌组":"预设牌组";
            settings.add(row(previewTitle,""));
            if(progress.isCustomRunsUnlocked())settings.add(row("自定义远征","已选 "+mods.size()+" 项"));
            if(progress.isDescensionModeUnlocked())settings.add(row("下潜挑战","当前等级 "+level));
            settings.add(row("返回",""));
            int choice=ask(deck.getCommanderCardName(),deck.getDescription(),settings,1,1,null,"expeditionSetup",null).selected.get(0);
            if(settings.get(choice).title.equals(previewTitle)){previewStartingDeck(deck);continue;}
            switch(settings.get(choice).title){
                case "开始远征" -> {
                    StaticData.instance().ensureAllCardsLoaded();
                    // Forge can change the selected deck during a run.
                    menuDecks=null;
                    if(flow.begin(new RogueStart(deck,!mods.isEmpty(),mods,level)))return;
                    showMessage("无法开始","请检查当前难度与自定义规则。");
                }
                case "自定义远征" -> {var choices=new ArrayList<Row>();var all=CustomRunModification.values();
                    for(var m:all)choices.add(new Row((mods.contains(m)?"✓　":"")+text.tr(m.getDisplayName()),text.tr(m.getRawDescription()),RogueStart.isForced(mods,m)));
                    choices.add(row("完成",""));int m=one("自定义远征","选择一项以切换",choices);if(m<all.length)mods=RogueStart.toggle(mods,all[m],!mods.contains(all[m]));}
                case "下潜挑战" -> {var levels=new ArrayList<Row>();for(int l=0;l<=DescensionLevel.getMaxLevel();l++){String reason=l==0?null:RogueStart.descensionLockText(progress,deck,l,!mods.isEmpty());levels.add(new Row("等级 "+l,text.tr(reason),reason!=null));}level=one("下潜挑战","各等级的挑战效果会逐级累加。",levels);}
                default -> {return;}
            }
        }
    }
    private void growth(RogueMetaProgress p){
        var effects=AetherEffect.values();
        while(true){var rows=new ArrayList<Row>();
            for(var e:effects){
                int rank=p.getAetherEffectRank(e), limit=e.getEffectiveMaxRank(p.getAetherUpgradeLevel());
                boolean active=p.getActiveAetherEffects().contains(e);
                rows.add(new Row(text.tr(e.getDisplayName()),text.tr(e.getDescriptionWithAllRanks(rank,p.getAetherUpgradeLevel())),
                    !p.canAffordNextRank(e),"",new Control("device",e.name(),rank,limit,p.nextRankCost(e),active)));
                rows.add(new Row(active?"卸下":"装备","",!p.canToggleAether(e),"",new Control("equip",e.name(),0,0,0,active)));
            }
            var nextUpgrade=AetherUpgrade.forLevel(p.getAetherUpgradeLevel()+1);
            String expansion=nextUpgrade==null?"工坊已升至最高级。":switch(nextUpgrade.level){
                case 1,3 -> "装备位 +1";case 2 -> "解锁新装置";default -> "装置等级上限 +1";
            }+"　·　"+nextUpgrade.sparkCost+" 火花、"+nextUpgrade.echoCost+" 回响";
            rows.add(command("expand","扩建工坊",expansion,nextUpgrade==null||!p.canAffordUpgrade(nextUpgrade)));
            rows.add(command("reset","重置装置","返还升级装置花费的全部回响。",false));
            rows.add(command("leave","返回","",false));
            int i=ask("以太工坊","已装备 "+p.getActiveAetherEffectCount()+" / "+p.getActiveAetherEffectSlots()+"　　回响 "+p.getTotalEchoes()+"　火花 "+p.getTotalSparks(),rows,1,1,null,"workshop",null).selected.get(0);
            var choice=rows.get(i).control;
            if(choice.kind.equals("leave"))return;
            if(choice.kind.equals("reset")){
                if(yes("重置以太装置？","全部装置将恢复至零级，已花费的回响将返还。"))
                    showMessage("以太工坊","已返还 "+p.resetAetherEffects()+" 回响。");
                continue;
            }
            if(choice.kind.equals("expand")){if(!p.purchaseAetherUpgrade(p.getAetherUpgradeLevel()+1))showMessage("无法扩建","当前资源或解锁条件不足。");continue;}
            var e=AetherEffect.valueOf(choice.key);
            if(choice.kind.equals("device"))p.upgradeAetherEffect(e);
            else if(choice.active)p.deactivateAetherEffect(e);else p.activateAetherEffect(e);
            p.save();
        }
    }
    private void browse(String title,List<Row> rows){
        // Selecting an entry shows its full details. Confirm with zero or one selected to return.
        ask(title,rows.isEmpty()?"尚无记录。":"选择条目可阅读详情。",rows,0,Math.min(1,rows.size()),null);
    }
    private void codex(RogueMetaProgress p){
        StaticData.instance().ensureAllCardsLoaded();
        var categories=List.of("指挥官","时空守卫","特质","见闻");
        int i=one("远征图鉴","",categories.stream().map(v->row(v,"")).toList());
        List<Row> rows=new ArrayList<>();
        switch(i){
            case 0 -> {
                var commanders=CodexHelper.codexCommanders(p);if(commanders.isEmpty())break;
                var d=commanders.get(one("指挥官图鉴","",commanders.stream().map(v->row(v.getCommanderCardName(),v.getThemeDescription())).toList()));
                for(var c:d.getRewardPoolCards())if(CodexHelper.state(p,d,c)!=CodexHelper.CodexState.UNKNOWN)rows.add(card(c));
            }
            case 1 -> {
                var planes=CodexHelper.codexPlanebounds().stream().filter(p::hasEncounteredPlanebound).toList();if(planes.isEmpty())break;
                var plane=planes.get(one("时空守卫","",planes.stream().map(v->row(v.planeName(),"")).toList()));
                var deck=RogueConfig.loadPlaneboundDeck(plane);
                if(deck!=null)for(var c:deck.getAllCardsInASinglePool().toFlatList().stream().distinct().toList())if(CodexHelper.state(p,plane,c)!=CodexHelper.CodexState.UNKNOWN)rows.add(card(c));
            }
            case 2 -> {for(var group:CodexHelper.getCodexTraitsByCategory().values())for(var e:group)if(CodexHelper.state(p,e)!=CodexHelper.CodexState.UNKNOWN)rows.add(effect(e));}
            case 3 -> {
                for(var e:CodexHelper.journal(p)){
                    String detail=e.story()?e.text():tutorialMessage(RogueTutorial.valueOf(e.id()));
                    rows.add(row(e.title(),detail));
                }
            }
        }
        browse(categories.get(i),rows);
    }
    private List<Map.Entry<PaperCard,Integer>> curveOrder(CardPool pool){
        var entries=new ArrayList<Map.Entry<PaperCard,Integer>>();
        pool.forEach(entries::add);
        var order=Comparator.comparing((PaperCard c)->c.getRules().getMainPart().getType().isLand())
                .thenComparingInt(c->c.getRules().getManaCost().getCMC())
                .thenComparing(PaperCard::getName).thenComparing(PaperCard::getEdition)
                .thenComparingInt(PaperCard::getArtIndex);
        entries.sort(Map.Entry.comparingByKey(order));
        return entries;
    }
    private void previewStartingDeck(RogueDeck commander){
        var deck=commander.getStartDeck();
        var rows=new ArrayList<Row>();
        for(var section:List.of(DeckSection.Main,DeckSection.Commander)){
            var cards=deck.get(section);
            if(cards==null)continue;
            for(var entry:curveOrder(cards)){
                var c=entry.getKey();
                rows.add(card(c,true,
                    new Control(section==DeckSection.Main?"main":"commander",
                        c.getName()+"|"+c.getEdition()+"|"+c.getArtIndex(),entry.getValue(),0,0,false)));
            }
        }
        rows.add(command("leave","返回","",false));
        ask(text.tr(commander.getCommanderCardName())+" · 起始预设",
            "主牌 "+deck.getMain().countAll()+" 张　主将 "+deck.getCommanders().size()+" 张",rows,1,1,null,"startingDeck",null);
    }

    private void edit(RogueRun run){
        var edits=new RogueDeckEdits(run);var deck=run.getCurrentDeck();
        var main=deck.getMain();var lands=run.basicLands();
        while(true){
            var cards=new ArrayList<PaperCard>();var rows=new ArrayList<Row>();
            for(var entry:curveOrder(main)){
                var c=entry.getKey();cards.add(c);
                int cost=RogueRun.removalCost(List.of(Map.entry(c,1)));
                rows.add(card(c,cost>run.getRemovalCredits(),
                    new Control("main",c.getName()+"|"+c.getEdition()+"|"+c.getArtIndex(),entry.getValue(),0,cost,false)));
            }
            int mainRows=rows.size();
            for(var c:lands){cards.add(c);rows.add(card(c,false,
                new Control("land",c.getName()+"|"+c.getEdition()+"|"+c.getArtIndex(),main.count(c),0,0,false)));}
            rows.add(command("undo","撤销调整","",!edits.canUndo()));rows.add(command("leave","返回路线","",false));
            int i=ask("整理牌组","主牌 "+main.countAll()+"　移除点数 "+run.getRemovalCredits(),rows,1,1,null,"deckEdit",null).selected.get(0);
            if(i==cards.size()+1){forge.localinstance.achievements.RogueCommanderAchievements.getInstance().evaluateRunAchievements(run);return;}
            if(i==cards.size()){edits.undo(e->{for(var item:e.cards()){if(e.removal())main.add(item.getKey(),item.getValue());else main.remove(item.getKey(),item.getValue());}});continue;}
            var c=cards.get(i);var unit=List.of(Map.entry(c,1));if(i<mainRows){
                String error=edits.remove(unit,()->main.remove(c,1));if(error!=null)showMessage("无法移出",error);
            }else{main.add(c);edits.added(unit);}
        }
    }
    public GameRules rules(){var r=battle.rules();r.setAppliedVariants(battle.variants());return r;}
    public void startMatch(RogueMatch m){battle=m;}
    public void afterBattle(Game g){
        CodexHelper.recordPlaneboundPublicCardsOwnedBy(battle.node().getRoguePlanebound(),g.getRegisteredPlayers(),List.of(g.getRegisteredPlayers().get(1)));
        IButton button=(IButton)Proxy.newProxyInstance(IButton.class.getClassLoader(),new Class[]{IButton.class},(p,m,a)->null);
        var view=(IWinLoseView<?>)Proxy.newProxyInstance(IWinLoseView.class.getClassLoader(),new Class[]{IWinLoseView.class},(p,m,a)->{
            switch(m.getName()){
                case "getBtnRestart","getBtnQuit","getBtnContinue": return button;
                case "showRewards": ((Runnable)a[0]).run();break;
                case "showMessage":showMessage((String)a[1],(String)a[0]);break;
                case "showCards":var names=new ArrayList<String>();for(var c:(Iterable<?>)a[1])names.add(text.tr(c.toString()));showMessage((String)a[0],String.join("\n",names));break;
            }return null;
        });
        var result=flow.matchOver(g.getView(),view);
        boolean endless=flow.offersEnding(result)&&RogueMetaProgress.getInstance().isEndlessModeUnlocked()&&yes("继续无尽远征？","本次已完成，可以进入下一轮。");
        flow.resultLeft(result,endless);if(flow.run()!=null)flow.save();
        showMessage(flow.resultTitle(result),flow.run()==null?"远征记录已保存。":"路线已保存。返回后可继续远征。");
    }
    public List<PaperCard> show(String title,List<PaperCard> cards,int max,String reroll,int cost,boolean enabled,int gold){
        showTutorial(RogueTutorial.CARD_REWARDS);
        var r=ask(title,"金币 "+gold,cards.stream().map(this::card).toList(),0,max,enabled?rerollLabel(cost):null,"cardRewards",null);
        return r.reroll?null:r.selected.stream().map(cards::get).toList();
    }
    public List<PaperCard> chooseCommanders(){
        var all=RogueConfig.getAllCards(StaticData.instance().getCommanderPredicate()::test);
        for(;;){var r=ask("选择指挥官","选择一位指挥官，或一对合法拍档。",all.stream().map(this::card).toList(),0,2,null);
            var cards=r.selected.stream().map(all::get).toList();if(cards.isEmpty()||RogueDecisions.commanders(cards))return cards;}
    }
    public int choosePortrait(PaperCard c,int current){return current;}
    public List<PaperCard> chooseCards(CardChoice c){
        var all=c.shown();var r=ask(c.title(),c.subtitle(),all.stream().map(this::card).toList(),c.min(),c.max(),null);
        return r.selected.stream().map(all::get).toList();
    }
    public boolean confirmReplaceRun(){return yes("替换远征？","开始新远征会结束原有路线。");}
    private <T> Pick<T> pick(String title,String body,List<T> all,Function<T,Row> display,ChoiceRerollContext rerolls,int min){
        var r=ask(title,body,all.stream().map(display).toList(),Math.min(min,all.size()),Math.min(1,all.size()),rerolls.remainingRerolls>0?"重新抽取":null);
        return new Pick<>(r.reroll,r.selected.isEmpty()?null:all.get(r.selected.get(0)));
    }
    public Pick<NPCEffect> chooseBoon(NPCContext c,ChoiceRerollContext rerolls){
        var story=String.join("\n\n",c.flavorTextChunks().stream().map(text::tr).toList());
        var p=pick(c.displayName(),story,c.choices(),v->row(v.label(),v.npcEffect()==null?"":v.npcEffect().getRawDescription()),rerolls,1);
        return new Pick<>(p.reroll(),p.choice()==null?null:p.choice().npcEffect());
    }
    public Pick<ChestEffect> chooseChest(List<ChestEffect> loot,RogueRun r,ChoiceRerollContext rolls){
        var reply=ask("宝箱","选择一件带上，也可以跳过。",loot.stream().map(this::effect).toList(),0,Math.min(1,loot.size()),rolls.remainingRerolls>0?"重新抽取":null,"chest",null);
        return new Pick<>(reply.reroll,reply.selected.isEmpty()?null:loot.get(reply.selected.get(0)));
    }
    public Pick<RogueEvent.EventChoice> chooseEvent(RogueEvent event,RogueRun run,ChoiceRerollContext rolls){
        return pick(event.getDisplayName(),event.getRawDescription(),event.getChoices(),v->{
            var e=v.effect();var preview=effect(e);boolean available=e.isChoiceAvailable(run);
            return new Row(text.eventChoice(v.label()),available?preview.detail():text.tr(e.getUnavailableReason(run)),!available,preview.cardName());
        },rolls,1);
    }
    public SanctumAnswer chooseSanctum(SanctumOffer offer){
        var opts=offer.options();var rows=new ArrayList<Row>();for(var o:opts)rows.add(new Row(text.tr(o.label()),text.tr(o.enabled()?o.description():o.disabledReason()),!o.enabled()));
        rows.add(row("跳过",""));int i=one("圣所","",rows);return i==opts.size()?new SanctumAnswer(SanctumAction.SKIP,null):opts.get(i).answer();
    }
    public ShopAnswer shop(ShopOffer o){
        while(true){var r=ask(o.title(),"持有金币　"+o.gold(),o.items().stream().map(v->card(v.card(),false,new Control("offer",v.card().getName(),0,0,v.getPrice(),false))).toList(),0,o.items().size(),o.rerollEnabled()?rerollLabel(o.rerollCost()):null,"market",null);
            var selected=new LinkedHashSet<BazaarItem>();r.selected.forEach(i->selected.add(o.items().get(i)));var a=new ShopAnswer(r.reroll,selected,o.tab());if(o.accepts(a))return a;showMessage("金币不足","请调整购买的商品。");}
    }
    private String rerollLabel(int cost){return cost>0?"重抽 · "+cost+" 金币":"免费重抽";}
    public <T> List<T> devPick(String title,List<T> all,List<T> current,int count){return current;}
    public void showPlaneboundEffects(NodePlanebound node,List<WrathfulEffect> wrath,List<CursedEffect> curses){
        var msgs=new ArrayList<String>();for(var list:List.<List<? extends RogueEffect>>of(wrath,curses))for(var e:list)msgs.add(text.tr(e.getDisplayName())+"　"+text.tr(e.getRawDescription()));showMessage("时空守卫",String.join("\n",msgs));
    }
    public void showResult(ResultKind kind,String title,String msg,List<Section> sections){
        var s=new StringBuilder(text.tr(msg));for(var part:sections){s.append("\n").append(text.tr(part.label())).append("　").append(text.tr(part.text()));if(part.cards()!=null)for(var c:part.cards())s.append("\n").append(text.tr(c.getName()));}showMessage(title,s.toString());
    }
    public void showTutorial(RogueTutorial t){
        var p=RogueMetaProgress.getInstance();
        if(p.hasSeenTutorial(t))return;
        showMessage(t.getTitle(),tutorialMessage(t));
        p.markTutorialSeen(t);
    }
    private String tutorialMessage(RogueTutorial t){
        return switch(t){
            case MAP_NAVIGATION -> "从当前层选择目的地。亮起的地点可以进入，连线决定下一层能去哪里。战斗胜利后可以获得新牌和金币，失去的生命会带到下一场。";
            case MATCH_UI -> "你的战场和手牌在下方。点击卡牌可查看详情，统帅可以从统帅区施放。右侧显示等待结算的堆叠，对局记录中可查看已经发生的行动。";
            case MATCH_CARD_HIGHLIGHTING -> "留意牌的发光边框。轮到你行动时，它会提示可以使用的牌。选择目标时，请查看当前目标和下一步提示。";
            case MATCH_PHASES_AND_YIELDS -> "用右下角的阶段栏推进对局。「自动」可在没有可用行动时让过优先权，「下阶段暂停」可让游戏在下一阶段停下。";
            case CARD_SELECTION_ZOOM -> "选中列表中的牌，右侧会显示卡图和规则文字。牌较多时可按牌名搜索或翻页。";
            case DECK_EDITOR -> "在路线中选择「整理牌组」。基本地可以自由增减，移除其他牌需花费移除点数。新增奖励牌或购买牌都会给你移除点数。当前调整可以撤销，返回路线后会保存。";
            case POST_BATTLE -> "选中的奖励牌已加入牌组。金币仅在本次远征中保留，回响可留到下次使用。战后生命最多保留到远征的生命上限。完成地点后会自动保存，下次进入本模式即可继续。";
            case CARD_REWARDS -> "通常会展示七张奖励牌，其中至少一张是秘稀。选择要加入牌组的牌，每加入一张便获得一个移除点数。花金币可重新抽取，每次重抽的费用增加两枚金币。未选择的牌会暂时离开奖励池，直到可供展示的牌不足。";
            case PRE_BATTLE -> "你将在当前时空与守卫进行一场指挥官单挑。混沌和换境异能照常触发，整场战斗都留在同一时空。";
            case ELITE_PLANEBOUND -> "下一层有精英守卫。击败它可以获得双倍回响、双倍金币，以及一张额外的秘稀奖励牌。";
            case BAZAAR -> "集市里的牌按稀有度定价。每买一张牌，获得一个移除点数。花金币可以更换商品，每次重抽的费用增加两枚金币。未买的牌会暂时移出，等奖励池不足时再回来。";
            case EVENT -> "旅途中会遇到随机事件。每个选项都有自己的结果，有些奖励需要付出代价。";
            case CHEST -> "每个宝箱有两份随机战利品，可能是金币、奖励池中的牌，或持续到本次远征结束的特质。你可以选一份带走，也可以跳过。";
            case SANCTUM -> "圣所提供三种服务，任选一项。休息可恢复生命至多到上限并治愈所有创伤，烹饪可获得一件随机食品道具，冥想可获得三个移除点数。";
            case RUN_COMPLETE -> "首次远征结束。无论胜败，你获得的回响都会保留，可在以太工坊重建和升级装置。「远征记录」可回顾战绩，「远征图鉴」可查看已发现的内容。";
            case AETHER -> "回响可用来重建和升级以太装置。每件已装备的装置占用一点以太能量，起初可同时装备三件。收集火花可以重建更多装置，提高能量上限。";
            case DESCENSION_UNLOCKED -> "曾赢得远征的指挥官可以挑战下潜。每一级都保留先前的难度效果。通关后，该指挥官解锁下一级，你也会获得一枚火花。";
            case DESCENSION_LEVEL_1_WIN -> "这位指挥官已解锁下潜二级。新难度会叠加在一级的效果之上。你获得了一枚火花，可在以太工坊使用。";
            case ENDLESS_MODE -> "击败最终守卫后，你可以结束远征，也可以带着当前牌组、金币、特质和随行牌踏上下一条路线。无尽等级越高，对手越强，集市的价格也越高。";
            case CARRY_CARDS -> "随行牌可以从统帅区施放，并可带到下一场战斗。道具和伙伴在战斗结束时须留在统帅区或战场上，否则失去。卷轴只有留在统帅区才能保留。";
            case CODEX -> "远征图鉴会记录你的发现。未知表示尚未遇见，已见表示曾展示或提供过，已获得表示曾加入牌组或在远征中取得。";
        };
    }
    public void mapChanged(RogueRun run){}
    public void runStarted(RogueRun run){}
    public void runEnded(){}
}
