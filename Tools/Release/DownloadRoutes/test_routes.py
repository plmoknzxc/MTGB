import copy
import gzip
import json
import tempfile
import unittest
from pathlib import Path

from routes import inventory, route, validate


class RouteTests(unittest.TestCase):
    def setUp(self):
        self.config = validate(json.loads(Path(__file__).with_name("policy.json").read_bytes()))
        self.shard = "art/" + "a"*64 + ".zip"
        self.update = "v2.0.6/MTGB-Windows-x64-from-2.0.5.zip"
        self.keys = {self.shard: None, self.update: "patch-v2.0.6"}

    def test_build(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "art").mkdir()
            (root / "art/index.json.gz").write_bytes(gzip.compress(json.dumps({
                "base": [{"id": "a"*64, "size": 10}], "extra": []
            }).encode()))
            release = {"tag_name": "patch-v2.0.6", "draft": False, "prerelease": False, "assets": [
                {"name": self.update.split("/")[1], "state": "uploaded", "size": 42, "digest": "sha256:"+"1"*64},
                {"name": "private.zip"}
            ]}
            (root / "releases.json").write_text(json.dumps([release, dict(release, tag_name="v3.0.0", draft=True)]))
            self.assertEqual(inventory(root), self.keys)

    def test_rejected_before_signing(self):
        for key in ("../account", "art/index.json.gz", self.shard+"?query", "art/"+"0"*64+".zip", "v5.0.0/MTGB-Windows-x64.zip"):
            with self.assertRaises(KeyError):
                route(key, self.keys, self.config, lambda _: self.fail("unexpected signature"))

    def test_policy_change(self):
        p = copy.deepcopy(self.config)
        p["mirrors"]["cdn"] = "https://cdn.example.org/updates/"
        p["art"]["sources"] = ["cdn", "r2"]
        p["updates"]["sources"] = ["r2", "github"]
        validate(p)
        answer = route(self.shard, self.keys, p, lambda key: "signed:"+key)
        self.assertEqual(answer["sources"][0]["url"], "https://cdn.example.org/updates/" + self.shard)
        answer = route(self.update, self.keys, p, lambda key: "signed:"+key)
        self.assertEqual(answer["sources"][0]["url"], "signed:"+self.update)
        self.assertEqual(answer["sources"][1]["url"],
                         "https://github.com/plmoknzxc/MTGB/releases/download/patch-v2.0.6/MTGB-Windows-x64-from-2.0.5.zip")
        for value in ([], ["github"], ["server"], ["r2", "r2"], ["not-defined"]):
            p["art"]["sources"] = value
            with self.assertRaises((KeyError, ValueError)):
                validate(p)

    def test_no_legacy_sources(self):
        for key in self.keys:
            response = route(key, self.keys, self.config, lambda _: "https://download.example.org/file")
            self.assertNotIn("server", [s["id"] for s in response["sources"]])
            self.assertTrue(all(s["url"].startswith("https://") for s in response["sources"]))
        p = copy.deepcopy(self.config)
        p["updates"]["sources"] = ["server"]
        with self.assertRaises(ValueError):
            validate(p)


if __name__ == "__main__":
    unittest.main()
