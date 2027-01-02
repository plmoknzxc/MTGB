"""MTGB download routing. Serve over a private Unix socket behind the pinned update origin."""
import argparse
import gzip
import json
import os
import re
import socketserver
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import urlsplit

PREFIX = "/updates/routes/v1/"
VERSION = r"[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}"
PACKAGE = re.compile(rf"v{VERSION}/MTGB-Windows-x64(?:-from-{VERSION})?\.zip")
SHARD = re.compile(r"art/[0-9a-f]{64}\.zip")
ALLOWED_ID = re.compile("[a-z][a-z0-9-]{0,23}")


def inventory(root):
    """Only the two published catalogs can authorize an object. Never sign arbitrary keys."""
    files = {}
    for release in json.loads((root / "releases.json").read_bytes()):
        tag = release["tag_name"].removeprefix("patch-")
        if release["draft"] or release["prerelease"] or not re.fullmatch("v" + VERSION, tag):
            continue
        for asset in release["assets"]:
            name = tag + "/" + asset["name"]
            if (PACKAGE.fullmatch(name) and asset["state"] == "uploaded" and asset["size"] > 0
                    and re.fullmatch("sha256:[A-Fa-f0-9]{64}", asset.get("digest") or "")):
                files[name] = release["tag_name"]
    with gzip.open(root / "art" / "index.json.gz", "rt", encoding="utf-8") as stream:
        art = json.load(stream)
    for row in art["base"] + art["extra"]:
        name = "art/" + row["id"] + ".zip"
        if not SHARD.fullmatch(name) or row["size"] <= 0:
            raise ValueError("invalid shard")
        files[name] = None
    if not any(PACKAGE.fullmatch(k) for k in files) or not any(SHARD.fullmatch(k) for k in files):
        raise ValueError("empty catalog")
    return files


def validate(config):
    for kind in ("art", "updates"):
        plan = config[kind]
        ids = plan["sources"]
        if not (isinstance(ids, list) and 1 <= len(ids) <= 6 and len(ids) == len(set(ids))):
            raise ValueError("invalid source count or duplicate source")
        for sid in ids:
            if not ALLOWED_ID.fullmatch(sid) or sid == "server" or (kind == "art" and sid == "github"):
                raise ValueError("invalid source")
            if sid not in ("r2", "github"):
                base = urlsplit(config["mirrors"][sid])
                if (base.scheme != "https" or not base.hostname or base.username is not None or
                        base.port not in (443, None) or base.query or base.fragment):
                    raise ValueError("invalid mirror")
        if type(plan["race"]) is not bool:
            raise ValueError("invalid race setting")
        for key, low, high in (("slowKiBps", 0, 65536), ("checkSeconds", 1, 60), ("switchPercent", 0, 300)):
            if type(plan[key]) is not int or not low <= plan[key] <= high:
                raise ValueError("invalid " + key)
    return config


def signer(credentials):
    import boto3
    from botocore.config import Config
    auth = json.loads(credentials.read_bytes())
    if not re.fullmatch("[a-f0-9]{32}", auth["account"]) or not re.fullmatch("[a-z0-9-]{3,63}", auth["bucket"]):
        raise ValueError("invalid R2 destination")
    s3 = boto3.client("s3", endpoint_url="https://" + auth["account"] + ".r2.cloudflarestorage.com",
                      region_name="auto", aws_access_key_id=auth["id"], aws_secret_access_key=auth["secret"],
                      config=Config(signature_version="s3v4", s3={"addressing_style": "path"}))

    def sign(path):
        return s3.generate_presigned_url("get_object", Params={"Bucket": auth["bucket"], "Key": "updates/" + path},
                                         ExpiresIn=900, HttpMethod="GET")
    return sign


def route(path, files, config, sign):
    if path not in files or not (PACKAGE.fullmatch(path) or SHARD.fullmatch(path)):
        raise KeyError(path)
    policy = config["art" if path.startswith("art/") else "updates"]
    sources = []
    for sid in policy["sources"]:
        row = {"id": sid}
        if sid == "r2":
            row["url"] = sign(path)
        elif sid == "github":
            tag = files[path]
            version, filename = path.split("/")
            if tag not in (version, "patch-" + version):
                raise ValueError("invalid release tag")
            row["url"] = f"https://github.com/plmoknzxc/MTGB/releases/download/{tag}/{filename}"
        else:
            row["url"] = config["mirrors"][sid].rstrip("/") + "/" + path
        sources.append(row)
    return {"v": 1, "path": path, "sources": sources,
            **{k: policy[k] for k in ("race", "checkSeconds", "slowKiBps", "switchPercent")}}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass  # No signed URLs or incoming request data in logs.

    def do_GET(self):
        path = self.path[len(PREFIX):]
        if not self.path.startswith(PREFIX) or path not in self.server.files:
            self.send_error(404)
            return
        try:
            answer = route(path, self.server.files, self.server.config, self.server.sign)
            body = json.dumps(answer, separators=(",", ":")).encode("ascii")
        except Exception:
            self.send_error(503)
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "private, no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--build", type=Path, help="print allowlist for a directory containing releases.json and art/index.json.gz")
    args.add_argument("--check", action="store_true")
    options = args.parse_args()
    if options.build:
        print(json.dumps(inventory(options.build), sort_keys=True, indent=2))
        return
    config = validate(json.loads(Path("policy.json").read_bytes()))
    files = json.loads(Path("allowed.json").read_bytes())
    if not isinstance(files, dict) or not files:
        raise ValueError("invalid allowlist")
    for key, tag in files.items():
        version = key.split("/")[0]
        if not ((SHARD.fullmatch(key) and tag is None) or
                (PACKAGE.fullmatch(key) and tag in (version, "patch-" + version))):
            raise ValueError("invalid allowlist entry")
    if options.check:
        print("Verified policy and", len(files), "approved ZIP paths")
        return
    sign = signer(Path(os.environ["CREDENTIALS_DIRECTORY"]) / "r2")
    sock = Path("/run/mtgb-routes/routes.sock")
    sock.unlink(missing_ok=True)
    with socketserver.UnixStreamServer(str(sock), Handler) as server:
        server.files, server.config, server.sign = files, config, sign
        sock.chmod(0o660)
        server.serve_forever()


if __name__ == "__main__":
    main()
