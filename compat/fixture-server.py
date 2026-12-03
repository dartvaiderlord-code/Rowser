from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit
from functools import partial
from pathlib import Path
import threading
class Handler(SimpleHTTPRequestHandler):
    count=0
    lock=threading.Lock()
    def do_GET(self):
        if urlsplit(self.path).path == '/cache-probe.html':
            with self.lock:
                Handler.count += 1
                version = Handler.count
            body=('<!doctype html><meta charset="utf-8"><title>Rowser cache</title>'
                  '<p id="version">'+str(version)+'</p>'
                  '<button id="action" onclick="this.textContent=\'clicked\'">Click</button>').encode()
            self.send_response(200)
            self.send_header('Content-Type','text/html; charset=utf-8')
            self.send_header('Cache-Control','public, max-age=0')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers();self.wfile.write(body)
            return
        super().do_GET()
ThreadingHTTPServer(('127.0.0.1',8765),partial(Handler,directory=str(Path(__file__).parent/'fixtures'))).serve_forever()
