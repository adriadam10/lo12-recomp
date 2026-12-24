#!/usr/bin/env python3
"""Answers as GitHub does about the latest release, with packages that are here, to try an update from one real package to another.

Why: the program asks a repository for its latest release, and there is none to test with before it is published.
Usage: tools/update_server.py VERSION PORT PACKAGE...    then run the older package with
       LO12_UPDATE_API=http://127.0.0.1:PORT/latest
"""

import functools
import hashlib
import http.server
import json
import sys
from pathlib import Path


class Handler(http.server.BaseHTTPRequestHandler):
    def __init__(self, latest: bytes, packages: dict[str, Path], *args):
        self.latest, self.packages = latest, packages
        super().__init__(*args)

    def do_GET(self) -> None:
        package = self.packages.get(self.path.removeprefix("/"))
        if self.path != "/latest" and not package:
            return self.send_error(404)
        body = package.read_bytes() if package else self.latest
        start = 0
        if have := self.headers.get("Range"):  # (a download that goes on)
            start = int(have.removeprefix("bytes=").split("-")[0])
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {start}-{len(body) - 1}/{len(body)}")
        else:
            self.send_response(200)
        self.send_header("Content-Length", str(len(body) - start))
        self.end_headers()
        self.wfile.write(body[start:])


def main() -> None:
    version, port, files = sys.argv[1], int(sys.argv[2]), [Path(p) for p in sys.argv[3:]]
    assets = [
        {
            "name": f.name,
            "size": f.stat().st_size,
            "digest": "sha256:" + hashlib.sha256(f.read_bytes()).hexdigest(),
            "browser_download_url": f"http://127.0.0.1:{port}/{f.name}",
        }
        for f in files
    ]
    latest = json.dumps({"tag_name": f"v{version}", "assets": assets}).encode()
    handler = functools.partial(Handler, latest, {f.name: f for f in files})
    http.server.ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()


if __name__ == "__main__":
    main()
