"""Read-only, loopback-only Dot Runtime status server. Python standard library."""
import argparse, hashlib, http.server, json, pathlib, time
from report import initialize, STATUS, SCHEMA, MAX_BYTES
ROOT=pathlib.Path(__file__).resolve().parent
class Handler(http.server.BaseHTTPRequestHandler):
    def send_content_headers(self,content_type):
        self.send_response(200)
        self.send_header("Content-Type",content_type)
        self.send_header("Cache-Control","no-store")
        self.send_header("X-Content-Type-Options","nosniff")
        self.send_header("Referrer-Policy","no-referrer")
        self.send_header("Content-Security-Policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'")
        self.end_headers()
    def status(self):
        if STATUS.is_symlink(): raise ValueError("Refusing symbolic link")
        with STATUS.open("rb") as f: raw=f.read(MAX_BYTES+1)
        if len(raw)>MAX_BYTES: raise ValueError("Oversized status")
        data=json.loads(raw)
        if data.get("schema")!=SCHEMA: raise ValueError("Invalid status schema")
        return raw,data
    def do_GET(self):
        host=self.headers.get("Host","")
        if host not in ("127.0.0.1:"+str(self.server.server_port),"localhost:"+str(self.server.server_port)):
            self.send_error(403);return
        path=self.path.split("?")[0]
        if path in ("/","/index.html"):
            self.send_content_headers("text/html; charset=utf-8")
            self.wfile.write((ROOT/"index.html").read_bytes())
        elif path=="/status.json":
            try: raw,_=self.status()
            except (OSError,ValueError,AttributeError): self.send_error(503);return
            self.send_content_headers("application/json; charset=utf-8");self.wfile.write(raw)
        elif path=="/events":
            self.send_content_headers("text/event-stream; charset=utf-8")
            last=None;heartbeat=0
            try:
                while True:
                    try:
                        raw,data=self.status()
                    except (OSError,ValueError,AttributeError):
                        self.wfile.write(b"event: invalid\ndata: {}\n\n");self.wfile.flush()
                        return
                    digest=hashlib.sha256(raw).hexdigest()
                    if digest!=last:
                        payload=json.dumps(data,ensure_ascii=False,separators=(",",":"))
                        self.wfile.write(("id: "+digest+"\ndata: "+payload+"\n\n").encode())
                        self.wfile.flush();last=digest;heartbeat=time.monotonic()
                    if time.monotonic()-heartbeat>=10:
                        self.wfile.write(b": heartbeat\n\n");self.wfile.flush();heartbeat=time.monotonic()
                    time.sleep(.2)
            except (BrokenPipeError,ConnectionResetError,OSError): pass
        else: self.send_error(404)
    def do_POST(self):self.send_error(405)
    def do_PUT(self):self.send_error(405)
    def do_DELETE(self):self.send_error(405)
    def log_message(self,*args):pass
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--port",type=int,default=56420)
    a=p.parse_args();initialize()
    with http.server.ThreadingHTTPServer(("127.0.0.1",a.port),Handler) as s:
        print(f"Dot Runtime: http://127.0.0.1:{s.server_port}/",flush=True)
        try:s.serve_forever()
        except KeyboardInterrupt:pass
if __name__=="__main__":main()
