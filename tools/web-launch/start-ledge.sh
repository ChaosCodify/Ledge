#!/usr/bin/env bash
# Start Ledge in your browser on macOS, Linux or ChromeOS (with Linux apps).
#
# A web page cannot load the app's engine from a plain folder, so this script
# serves the folder from 127.0.0.1 on this computer. Nothing goes to the
# internet. Close this window, or press Ctrl+C, to stop it.
#
# Run it with:  sh start-ledge.sh

set -u
cd "$(dirname "$0")" || exit 1

# A found command is not a working one: some systems ship a stub that only
# prints "install me". Run it once, quietly, before we trust it.
works() {
  "$@" >/dev/null 2>&1
}

free_port() {
  ! (exec 3<>"/dev/tcp/127.0.0.1/$1") >/dev/null 2>&1
}

PORT=8400
while ! free_port "$PORT"; do
  PORT=$((PORT + 1))
  if [ "$PORT" -gt 8500 ]; then
    echo "Ports 8400 to 8500 are busy. Close other servers and try again."
    exit 1
  fi
done
URL="http://127.0.0.1:$PORT/"

if command -v python3 >/dev/null 2>&1 && works python3 -c "pass"; then
  SERVE=(python3 -m http.server "$PORT" --bind 127.0.0.1)
elif command -v python >/dev/null 2>&1 && works python -c "pass"; then
  SERVE=(python -m http.server "$PORT" --bind 127.0.0.1)
elif command -v node >/dev/null 2>&1 && works node -e 0; then
  SERVE=(node -e '
const http = require("http"), fs = require("fs"), path = require("path");
const root = process.cwd();
const types = {".html":"text/html",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".png":"image/png",".ico":"image/x-icon",".svg":"image/svg+xml",".webmanifest":"application/manifest+json",".json":"application/json"};
const port = Number(process.argv[1]);
http.createServer((req, res) => {
  let rel = decodeURIComponent(req.url.split("?")[0]);
  if (rel.endsWith("/")) rel += "index.html";
  const file = path.join(root, rel);
  if (path.relative(root, file).startsWith("..")) { res.writeHead(403); res.end("No"); return; }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); res.end("Not found"); return; }
    res.writeHead(200, {"Content-Type": types[path.extname(file)] || "application/octet-stream", "Cache-Control": "no-store"});
    res.end(data);
  });
}).listen(port, "127.0.0.1");
' "$PORT")
elif command -v php >/dev/null 2>&1 && works php -v; then
  SERVE=(php -S "127.0.0.1:$PORT")
else
  echo "Ledge needs one of these to open the folder: python3, node or php."
  echo "None of them answered on this computer."
  echo "You can also use the hosted version, at the address on the download page."
  exit 1
fi

echo
echo "  Ledge 0.3.0 (beta)"
echo "  Address: $URL"
echo "  Keep this window open. Press Ctrl+C to stop."
echo

"${SERVE[@]}" &
SERVER=$!
trap 'kill "$SERVER" 2>/dev/null' EXIT INT TERM

# Wait for the server to answer, then open the browser.
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
  sleep 0.5
  if ! free_port "$PORT"; then
    case "$(uname -s)" in
      Darwin) open "$URL" >/dev/null 2>&1 ;;
      *) xdg-open "$URL" >/dev/null 2>&1 ;;
    esac
    echo "  Open in your browser: $URL"
    break
  fi
done

wait "$SERVER"
