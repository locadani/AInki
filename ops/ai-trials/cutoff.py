#!/usr/bin/env python3
"""Send one OpenAI request and cut the connection after about 1 second.

Needs OPENAI_API_KEY in the environment. Standard library only, no retries.

    python3 cutoff.py           the cut-off request
    python3 cutoff.py --full    the same request, left to finish: the control. It
                                prints the usage OpenAI reports, to compare with
                                what the dashboard shows for the cut-off request.
"""
import http.client
import json
import os
import socket
import sys
import time
from datetime import datetime, timezone

HOST = "api.openai.com"
MODEL = "gpt-6-luna"
CUT_AFTER_SECONDS = 1.0
MAX_OUTPUT_TOKENS = 4000

# US dollars per 1M tokens, Standard tier, checked 2026-12-14:
# https://developers.openai.com/api/docs/pricing
INPUT_PRICE = 0.10
OUTPUT_PRICE = 0.50

PROMPT = (
    "Write a story of at least 5,000 words about a lighthouse keeper. "
    "Write the whole story: do not stop early and do not summarize."
)

BODY = {
    "model": MODEL,
    "input": PROMPT,
    "max_output_tokens": MAX_OUTPUT_TOKENS,
    "reasoning": {"effort": "none"},  # no hidden thinking tokens
    "service_tier": "default",        # Standard prices, whatever the project is set to
    "store": True,
    "stream": False,
}


def utc_now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M:%S.%f")[:-3] + " UTC"


def check_key(auth):
    """Free call: fails here, not in the test, if the key or model is wrong."""
    conn = http.client.HTTPSConnection(HOST, timeout=30)
    conn.request("GET", "/v1/models/" + MODEL, headers=auth)
    response = conn.getresponse()
    text = response.read().decode(errors="replace")
    conn.close()
    if response.status != 200:
        sys.exit(f"Key/model check failed, nothing was sent. HTTP {response.status}\n{text}")


def full(auth):
    """The same request, with time to finish. Costs up to the amount printed below."""
    print("FULL RUN, left to finish. Sent:", utc_now(), flush=True)
    conn = http.client.HTTPSConnection(HOST, timeout=300)
    conn.request("POST", "/v1/responses", body=json.dumps(BODY),
                 headers={**auth, "Content-Type": "application/json"})
    response = conn.getresponse()
    text = response.read().decode(errors="replace")
    conn.close()
    print("Answered:", utc_now(), "HTTP", response.status)
    if response.status != 200:
        sys.exit(text)
    usage = json.loads(text).get("usage", {})
    print("usage:", json.dumps(usage))
    cost = (usage.get("input_tokens", 0) * INPUT_PRICE
            + usage.get("output_tokens", 0) * OUTPUT_PRICE) / 1_000_000
    print(f"Cost by the list price: ${cost:.6f}")
    print("Now compare the dashboard's Requests, Input tokens and Output tokens "
          "with this usage.")


def main():
    key = os.environ.get("OPENAI_API_KEY", "").strip()
    if not key:
        sys.exit("OPENAI_API_KEY is not set. Nothing was sent.")
    auth = {"Authorization": "Bearer " + key}
    check_key(auth)

    if "--full" in sys.argv:
        return full(auth)

    # One token per byte is more than the real count; 50 covers message formatting.
    max_input = len(PROMPT.encode()) + 50
    max_cost = (max_input * INPUT_PRICE + MAX_OUTPUT_TOKENS * OUTPUT_PRICE) / 1_000_000

    print(f"POST https://{HOST}/v1/responses")
    print(json.dumps(BODY, indent=2))
    print(f"\nA full answer costs at most ${max_cost:.6f} "
          f"(<= {max_input} input + {MAX_OUTPUT_TOKENS} output tokens).\n")

    conn = http.client.HTTPSConnection(HOST, timeout=30)
    conn.connect()
    conn.request("POST", "/v1/responses", body=json.dumps(BODY),
                 headers={**auth, "Content-Type": "application/json"})
    sent_at, start = utc_now(), time.monotonic()
    print("Request sent:   ", sent_at, flush=True)

    sock = conn.sock
    sock.settimeout(CUT_AFTER_SECONDS)
    try:
        response = conn.getresponse()
    except socket.timeout:
        sock.shutdown(socket.SHUT_RDWR)
        conn.close()
        print("Connection cut: ", utc_now())
        print(f"Cut after {time.monotonic() - start:.2f} s, with no response received.")
        return

    print(f"\nNOT A VALID TEST: OpenAI answered after {time.monotonic() - start:.2f} s "
          f"with HTTP {response.status}, before the cut.")
    if response.status != 200:
        sock.settimeout(30)
        print(response.read().decode(errors="replace"))
    conn.close()
    sys.exit(1)


if __name__ == "__main__":
    main()
