"""Record answers of the Levelsmith core's service into the fake service's recordings.

    python -X utf8 -B scripts/record_routes.py /api/places /api/engine /api/styles

Starts the core's HTTP handler in this process on a free port (no server is left running), reads each route,
writes its body to native/crates/fake-service/recordings/<file>.json and adds or replaces its entry in index.json.
The owner's home folder is replaced by C:\\Users\\owner in the bodies, so recordings carry no personal path.
The core is LEVELSMITH_PROJECT, or ~/Documents/GitHub/advanced-roguelike-prototype.
"""
import json
import os
import sys
import threading
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECORDINGS = HERE.parent / "native" / "crates" / "fake-service" / "recordings"
PROJECT = Path(os.environ.get("LEVELSMITH_PROJECT") or Path.home() / "Documents" / "GitHub" / "advanced-roguelike-prototype")


def file_for(route):
    return route.strip("/").removeprefix("api/").replace("/", "-").replace("?", "-").replace("=", "-") + ".json"


def main():
    routes = sys.argv[1:]
    if not routes:
        sys.exit(__doc__)
    sys.path.insert(0, str(PROJECT / "experiences" / "levelsmith" / "atelier"))
    import serveur
    server = ThreadingHTTPServer(("127.0.0.1", 0), serveur.Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    index_path = RECORDINGS / "index.json"
    index = json.loads(index_path.read_text("utf-8"))
    home = str(Path.home())
    try:
        for route in routes:
            url = f"http://127.0.0.1:{server.server_address[1]}{route}"
            try:
                with urllib.request.urlopen(url, timeout=120) as r:
                    status, body = r.status, r.read()
            except urllib.error.HTTPError as e:
                status, body = e.code, e.read()
            data = json.loads(body)
            text = json.dumps(data, ensure_ascii=False, indent=1)
            text = text.replace(json.dumps(home)[1:-1], "C:\\\\Users\\\\owner")
            name = file_for(route)
            (RECORDINGS / name).write_text(text + "\n", "utf-8")
            index = [e for e in index if e["path"] != route] + [{"path": route, "status": status, "file": name}]
            print(status, route, "->", name)
    finally:
        server.shutdown()
    index_path.write_text(json.dumps(index, indent=2) + "\n", "utf-8")


if __name__ == "__main__":
    main()
