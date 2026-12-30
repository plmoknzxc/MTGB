"""Run synthetic combinations outside the release catalog and case ledger.

Run from the repo root after an offline release build with CARGO_TARGET_DIR
and MTGB_SA_TRIAL pointing to its cache and trial. The probe does not modify
the source scripts, approval list, public identifiers or release binaries.
"""
from pathlib import Path
import json
import hashlib
import os
import subprocess
import sys
import tempfile
from unittest.mock import patch

import auto_family
import catalog
import mechanism_reuse

HERE=Path(__file__).resolve().parent
BODIES={
    "Test Recovery and Extort":("K:Extort\nK:Flying\nK:Soulshift:4",
        r"Flying\nSoulshift 4 (When this creature dies, you may return target Spirit card with mana value 4 or less from your graveyard to your hand.)\nExtort (Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain that much life.)"),
    "Test Tokens and Extort":("K:Afterlife:2\nK:Extort",
        r"Extort (Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain that much life.)\nAfterlife 2 (When this creature dies, create two 1/1 white and black Spirit creature tokens with flying.)"),
    "Test Multiple Keywords":("K:Bushido:2\nK:Exalted\nK:Indestructible\nK:Flying",
        "Flying, exalted, indestructible, bushido 2"),
}


def prepare(engine,out):
    rev,scripts,tokens,headers,local,zh=catalog.load_sources(engine)
    trial=json.loads(Path(os.environ["MTGB_SA_TRIAL"]).read_bytes())
    index=out/"CardSearch.jsonl"
    index.write_bytes((catalog.ASSETS/index.name).read_bytes())
    with index.open("a",encoding="utf8") as f:
        for number,(name,(body,oracle)) in enumerate(BODIES.items(),1):
            assert name not in scripts and name not in trial["checks"]
            script=f"Name:{name}\nManaCost:2 W B\nTypes:Creature Human\nPT:3/3\n{body}\nOracle:{oracle}\n"
            scripts[name]=[script]
            zh[name]="组合测试"+str(number)
            trial["cards"][name]=auto_family.fingerprint(script)
            trial["checks"][name]=mechanism_reuse.profile(script)
            assert trial["checks"][name],name
            f.write(json.dumps(dict(key="TEST/"+str(number),name=name,layout="normal"))+"\n")
    test=out/"probe.json"
    test.write_text(json.dumps(trial),encoding="utf8")
    with patch.dict(os.environ,MTGB_SA_TRIAL=str(test)),patch.object(catalog,"ASSETS",out),patch.object(
            catalog,"load_sources",return_value=(rev,scripts,tokens,headers,local,zh)):
        catalog.build(engine,out/"mtgb-name-faces.txt")
    return trial


def run(engine,out):
    trial=prepare(engine,out)
    deps=Path(os.environ["CARGO_TARGET_DIR"])/"release/deps"
    env=dict(os.environ,MTGB_SA_CARDS=str(out/"mtgb-cards.rs"),MTGB_SA_PRINTINGS=str(out/"mtgb-printings.tsv"),
             MTGB_SA_NAME_INDEX=str(out/"mtgb-name-faces.txt"))
    args=["rustc","--edition=2021","-L","dependency="+str(deps)]
    for crate in ["serde","serde_json","mtg_engine"]:
        lib,=deps.glob("lib"+crate+"-*.rlib")
        args.extend(["--extern",crate+"="+str(lib)])
    def compile_source(source,output,*extra):
        subprocess.run(args+[str(HERE/source),"-o",str(output),*extra],env=env,check=True)
    lib=out/"libmtgb_sa.rlib"
    compile_source("src/printing.rs",lib,"--crate-name","mtgb_sa","--crate-type","rlib")
    args.extend(["--extern","mtgb_sa="+str(lib)])
    exe=out/("mtgb-sa.exe" if os.name=="nt" else "mtgb-sa")
    compile_source("src/main.rs",exe)
    rows=(out/"mtgb-printings.tsv").read_bytes()
    header="SA27\t"+hashlib.sha256(exe.read_bytes()).hexdigest()+"\t"+hashlib.sha256(rows).hexdigest()+"\n"
    (out/"printings.tsv").write_bytes(header.encode()+rows)
    subprocess.run([str(exe),"--check-catalog"],check=True)
    with patch.dict(os.environ,MTGB_SA_WORKER=str(exe)):
        from pipeline_smoke import check
        for name in BODIES:
            check(name,trial["checks"][name])
            print("PASS protocol",name,flush=True)
    for suite in ["catalog_modular","catalog_auto","catalog_combat"]:
        binary=exe.with_name(suite+exe.suffix)
        compile_source("tests/"+suite+".rs",binary,"--test")
        subprocess.run([str(binary)],check=True,env={k:v for k,v in env.items() if not k.startswith("MTGB_SA_")})


if __name__=="__main__":
    with tempfile.TemporaryDirectory(prefix="mtgb-composition-") as d:
        run(Path(sys.argv[1]),Path(d))
