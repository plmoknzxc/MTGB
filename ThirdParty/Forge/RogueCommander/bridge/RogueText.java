package mtgb.bridge;

import com.google.gson.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.regex.*;

final class RogueText {
    private static final Pattern REFERENCES=Pattern.compile("\\{\\{([^{}]+)}}|\\[\\[([^\\]]+)]]");
    private final Map<String,String> words = new HashMap<>();
    private final Map<String,String> campaignLabels;
    private final Map<String,String> oracle = new HashMap<>();
    private final Map<String,String> types = new HashMap<>();
    private final List<Map.Entry<Pattern,String>> formats = new ArrayList<>();
    RogueText(Path assets) throws Exception {
        try (var in = getClass().getResourceAsStream("/zh.json")) {
            var data = JsonParser.parseString(new String(in.readAllBytes(),StandardCharsets.UTF_8)).getAsJsonObject();
            data.entrySet().forEach(e -> words.put(e.getKey(),e.getValue().getAsString()));
            // Some event choices reach the bridge after Forge has expanded its links.
            for(var e:data.entrySet()){
                var refs=REFERENCES.matcher(e.getKey());
                if(refs.find())words.putIfAbsent(refs.replaceAll(m->Matcher.quoteReplacement(referenceName(m))),e.getValue().getAsString());
            }
        }
        campaignLabels=Map.copyOf(words);
        var cardLines=Files.readAllLines(assets.resolve("res/languages/cardnames-zh-CN.txt"));
        for(String resource : List.of("/supplement-cards-zh.txt", "/rogue-cards-zh.txt")){
            try(var cards=getClass().getResourceAsStream(resource)){
                cardLines.addAll(new String(cards.readAllBytes(),StandardCharsets.UTF_8).lines().toList());
            }
        }
        for (String line : cardLines) {
            String[] fields = line.split("\\|",4);
            if(fields.length >= 2 && !fields[1].isBlank())words.put(fields[0],fields[1]);
            if(fields.length >= 3 && !fields[2].isBlank())types.put(fields[0],fields[2]);
            if(fields.length == 4 && !fields[3].isBlank())oracle.put(fields[0],fields[3].replace("\\n","\n"));
        }
        var placeholder=Pattern.compile("\\{\\d+\\}|%[sd]");
        var letters=Pattern.compile("[A-Za-z]{2,}");
        var templates=words.entrySet().stream().filter(e->placeholder.matcher(e.getKey()).find() && letters.matcher(e.getKey()).find())
            .sorted(Comparator.<Map.Entry<String,String>>comparingInt(e->e.getKey().length()).reversed()).toList();
        for(var e:templates){
            var token=placeholder.matcher(e.getKey());
            if(!token.find())continue;
            token.reset();int end=0;StringBuilder rule=new StringBuilder();List<String> slots=new ArrayList<>();
            while(token.find()){rule.append(Pattern.quote(e.getKey().substring(end,token.start()))).append("(.+?)");slots.add(token.group());end=token.end();}
            rule.append(Pattern.quote(e.getKey().substring(end)));
            String value=e.getValue();
            for(int i=0;i<slots.size();i++){
                String slot=slots.get(i), marker="§"+(i+1)+"§";
                if(slot.startsWith("%"))value=value.replaceFirst(Pattern.quote(slot),marker);
                else value=value.replace(slot,marker);
            }
            formats.add(Map.entry(Pattern.compile(rule.toString()),value));
        }
    }
    String tr(String input){
        if(input==null||input.isBlank())return "";
        String s=input.strip();
        if(s.matches("[^|]+\\|[A-Z0-9]+\\|\\d+"))s=s.substring(0,s.indexOf('|'));
        String value=words.get(s);
        if(value==null){
            if(s.contains("\n"))return String.join("\n",s.lines().map(this::tr).toList());
            for(var f:formats){var m=f.getKey().matcher(s);if(!m.matches())continue;
                value=f.getValue();for(int i=1;i<=m.groupCount();i++)value=value.replace("§"+i+"§",words.getOrDefault(m.group(i),m.group(i)));break;}
        }
        String raw=value==null?s:value;
        return REFERENCES.matcher(raw).replaceAll(m->{String key=referenceName(m);return Matcher.quoteReplacement(words.getOrDefault(key,key));});
    }
    private static String referenceName(MatchResult m){
        String name=m.group(1)==null?m.group(2):m.group(1);
        int edition=name.indexOf('|');
        return edition<0?name:name.substring(0,edition);
    }
    String printedRules(String name){return oracle.getOrDefault(name,"");}
    String type(forge.card.ICardFace face){return types.getOrDefault(face.getName(),face.getType().toString());}
    String eventChoice(String label){return tr(campaignLabels.getOrDefault(label,label));}
    String rules(forge.item.PaperCard card){
        String printed=oracle.get(card.getName());
        return printed!=null?printed:tr(card.getRules().getOracleText());
    }
}
