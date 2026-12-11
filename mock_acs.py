# Stand-in for ACS Email: logs each send request and accepts it.
import json, os
from http.server import BaseHTTPRequestHandler, HTTPServer
OUT = "/tmp/uo/acs_requests"; os.makedirs(OUT, exist_ok=True)
n = [0]
class H(BaseHTTPRequestHandler):
    def do_POST(self):
        raw = self.rfile.read(int(self.headers["Content-Length"]))
        n[0] += 1
        body = json.loads(raw)
        for a in body.get("attachments", []):
            a["contentInBase64"] = f"<{len(a['contentInBase64'])} chars> " + a["contentInBase64"][:24]
        with open(f"{OUT}/{n[0]:02d}.json", "w") as f:
            json.dump({"path": self.path, "body": body}, f, indent=1)
        self.send_response(202)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"id":"mock","status":"Running"}')
    def log_message(self, *a): pass
HTTPServer(("127.0.0.1", 9912), H).serve_forever()
