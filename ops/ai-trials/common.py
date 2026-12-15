"""Shared by the two test scripts. The key is read from the environment only."""
import json, os, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = os.environ.get("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1")


def key():
    value = os.environ.get("OPENROUTER_API_KEY")
    if not value:
        sys.exit("Set OPENROUTER_API_KEY first:  export OPENROUTER_API_KEY=...")
    return value


def post(path, body, token):
    """Returns (reply or None, error text or None, seconds taken)."""
    request = urllib.request.Request(
        BASE + path,
        data=json.dumps(body).encode(),
        headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"},
    )
    start = time.time()
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            reply = json.load(response)
    except urllib.error.HTTPError as e:
        return None, "HTTP %s: %s" % (e.code, e.read().decode(errors="replace")[:400]), time.time() - start
    except Exception as e:
        return None, str(e), time.time() - start
    if "error" in reply:
        return None, str(reply["error"])[:400], time.time() - start
    return reply, None, time.time() - start


def median(values):
    values = sorted(values)
    return values[len(values) // 2] if values else 0.0


def save(name, text):
    path = HERE / "results" / ("%s-%s.md" % (name, time.strftime("%Y%m%d-%H%M%S")))
    path.parent.mkdir(exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path
