#!/usr/bin/env python3
"""Call one Paper desktop MCP tool from the shell (the Paper app must be running).

    scripts/paper.py list                              # tool names + descriptions
    scripts/paper.py get_basic_info '{}'
    scripts/paper.py get_jsx '{"nodeId":"JHK-0","includeNodeIds":false}'
    scripts/paper.py get_screenshot '{"nodeId":"JHK-0"}'   # image blocks are saved as PNG files

Prints text results; image results are written to $PAPER_OUT (default /tmp/paper-shots) and their paths printed.
"""
import base64, json, os, subprocess, sys, time

PAPER = os.path.expanduser("~/.paper/bin/paper")

def main():
    if len(sys.argv) < 2:
        print(__doc__); sys.exit(2)
    tool = sys.argv[1]
    args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
    p = subprocess.Popen([PAPER, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def send(m): p.stdin.write(json.dumps(m) + "\n"); p.stdin.flush()
    def recv(want):
        while True:
            line = p.stdout.readline()
            if not line: raise SystemExit("paper mcp closed")
            m = json.loads(line)
            if m.get("id") == want: return m
    send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "tw-cli", "version": "1"}}})
    recv(1)
    send({"jsonrpc": "2.0", "method": "notifications/initialized"})
    if tool == "list":
        send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        for t in recv(2)["result"]["tools"]:
            print(f"- {t['name']}: {t.get('description','').splitlines()[0][:160]}")
            print("  params:", json.dumps(t.get("inputSchema", {}).get("properties", {}))[:400])
    else:
        send({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": args}})
        r = recv(2)
        if "error" in r: print("ERROR:", json.dumps(r["error"])); sys.exit(1)
        out = os.environ.get("PAPER_OUT", "/tmp/paper-shots"); os.makedirs(out, exist_ok=True)
        for i, c in enumerate(r["result"].get("content", [])):
            if c.get("type") == "text": print(c["text"])
            elif c.get("type") == "image":
                f = os.path.join(out, f"{tool}-{int(time.time()*1000)}-{i}.png")
                open(f, "wb").write(base64.b64decode(c["data"])); print("IMAGE:", f)
        if r["result"].get("isError"): sys.exit(1)
    p.stdin.close(); p.terminate()

if __name__ == "__main__":
    main()
