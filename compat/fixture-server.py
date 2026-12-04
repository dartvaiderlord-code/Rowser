from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit
from functools import partial
from pathlib import Path
import threading
class Handler(SimpleHTTPRequestHandler):
    count=0
    asset_count=0
    lock=threading.Lock()
    def do_GET(self):
        path=urlsplit(self.path).path
        if path == '/turbo-probe.html':
            body=('<!doctype html><meta charset="utf-8"><title>Rusty Turbo</title><link rel="icon" href="data:,">'
                  '<script>window.addEventListener("pageshow",function(e){window.wasRestored=e.persisted;});</script>'
                  '<input id="q"><a href="/turbo-probe.html?step=2">Next</a>').encode()
            self.send_response(200)
            self.send_header('Content-Type','text/html; charset=utf-8')
            self.send_header('Cache-Control','public, max-age=60')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers();self.wfile.write(body)
            return
        if path == '/scroll-probe.html':
            body=('<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'
                  '<title>Rusty scroll probe</title><link rel="icon" href="data:,">'
                  '<div style="height:6000px;background:linear-gradient(white,gray)">Scroll test</div>').encode()
            self.send_response(200)
            self.send_header('Content-Type','text/html; charset=utf-8')
            self.send_header('Cache-Control','no-store')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers();self.wfile.write(body)
            return
        if path == '/nav-probe.html':
            body=('<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'
                  '<title>Rusty navigation</title><link rel="icon" href="data:,">'
                  '<script src="/nav-shared.js"></script><a id="next" style="display:inline-block;padding:20px" href="/nav-probe.html?step=2">Next page</a>').encode()
            self.send_response(200)
            self.send_header('Content-Type','text/html; charset=utf-8')
            self.send_header('Cache-Control','no-store')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers();self.wfile.write(body)
            return
        if path == '/nav-shared.js':
            with self.lock:
                Handler.asset_count += 1
                version = Handler.asset_count
            body=('window.sharedAssetVersion='+str(version)+';').encode()
            self.send_response(200)
            self.send_header('Content-Type','application/javascript')
            self.send_header('Cache-Control','public, max-age=3600')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers();self.wfile.write(body)
            return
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
