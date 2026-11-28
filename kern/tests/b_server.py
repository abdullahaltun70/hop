import http.server, sys, datetime
LOG = sys.argv[2]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        c = self.headers.get('Cookie', '')
        with open(LOG, 'a') as f:
            f.write(f"{self.path}\t{c}\n")
        self.send_response(200)
        if self.path.startswith('/zet'):
            exp = (datetime.datetime.utcnow() + datetime.timedelta(days=30)).strftime('%a, %d %b %Y %H:%M:%S GMT')
            self.send_header('Set-Cookie', f'verhuis=ingelogd-42; Expires={exp}; Path=/')
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(f"<html><body>cookie=[{c}]</body></html>".encode())
    def log_message(self, *a): pass
http.server.HTTPServer(('127.0.0.1', int(sys.argv[1])), H).serve_forever()
