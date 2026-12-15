"""Makes a card for every word in words.json with every model, using prompts/standard.txt of the repository.
Models are shown as A, B, C... so you can judge the cards before reading the names."""
import json, random, re
from common import HERE, key, post, median, save

# (model, reasoning effort). Round two; round one's prompt is in results/standard-round1.txt.
MODELS = [
    ("openai/gpt-6.1-terra", "none"),
    ("openai/gpt-6-luna", "low"),
]
RUNS = 2  # each card twice, to see whether a model is consistent

FIELDS = {"word": "string", "translation": "string", "explanation": "string",
          "understood_word": "string", "from_sentence": "boolean", "problem": "boolean"}
SCHEMA = {"type": "object", "additionalProperties": False, "required": list(FIELDS),
          "properties": {name: {"type": kind} for name, kind in FIELDS.items()}}


def fill(template, values):
    """A line whose value is empty is left out. So is a whole paragraph (text between
    blank lines) when all its values are empty. One pass, so a placeholder typed by a
    user stays as text."""
    kept = []
    for paragraph in template.strip().split("\n\n"):
        names = re.findall(r"\{\{(\w+)\}\}", paragraph)
        if names and not any(values.get(n) for n in names):
            continue
        lines = []
        for line in paragraph.split("\n"):
            used = re.findall(r"\{\{(\w+)\}\}", line)
            if not used or any(values.get(n) for n in used):
                lines.append(re.sub(r"\{\{(\w+)\}\}",
                                    lambda m: values.get(m.group(1), m.group(0)), line))
        kept.append("\n".join(lines))
    return "\n\n".join(kept)


def main():
    token = key()
    template = (HERE.parent.parent / "prompts" / "standard.txt").read_text(encoding="utf-8")
    words = json.loads((HERE / "words.json").read_text(encoding="utf-8"))
    letters = [chr(ord("A") + i) for i in range(len(MODELS))]
    random.shuffle(letters)
    named = sorted(zip(letters, MODELS))
    stats = {letter: {"cost": [], "time": [], "failed": 0} for letter, _ in named}
    out = ["# Card text test", ""]

    for case in words:
        values = {"learning_language": "German", "starting_language": "Italian",
                  "level": "B1", "detail": "Normal", "focus": "", "note": "",
                  "input": "", "target": "", "current_card": "", "hints": ""}
        values.update(case["values"])
        out += ["## " + case["name"], "", "Expect: " + case["expect"], ""]
        for run, (letter, (model, effort)) in [(r, m) for m in named for r in range(1, RUNS + 1)]:
            reply, error, seconds = post("/chat/completions", {
                "model": model,
                "messages": [{"role": "user", "content": fill(template, values)}],
                "reasoning": {"effort": effort},
                "max_tokens": 1500,
                "response_format": {"type": "json_schema", "json_schema": {
                    "name": "card", "strict": True, "schema": SCHEMA}},
                "provider": {"require_parameters": True},
            }, token)
            out.append("### %s, try %d" % (letter, run))
            try:
                if error:
                    raise ValueError(error)
                card = json.loads(reply["choices"][0]["message"]["content"])
                usage = reply.get("usage", {})
                stats[letter]["cost"].append(usage.get("cost") or 0.0)
                stats[letter]["time"].append(seconds)
                if card["problem"]:
                    out.append("**PROBLEM reported**")
                else:
                    out += ["**%s** — %s" % (card["word"], card["translation"]), "",
                            "\n".join("> " + l for l in card["explanation"].splitlines())]
                out.append("\n_%.1f s, %s tokens in, %s out, $%.6f, understood: %s_" % (
                    seconds, usage.get("prompt_tokens"), usage.get("completion_tokens"),
                    usage.get("cost") or 0.0, card["understood_word"]))
            except Exception as e:
                stats[letter]["failed"] += 1
                out.append("FAILED: %s" % e)
            out.append("")
            print(case["name"], letter, "%.1fs" % seconds, "FAILED" if error else "")

    out += ["## Which model is which (judge the cards first)", ""]
    for letter, (model, effort) in named:
        s = stats[letter]
        average = sum(s["cost"]) / len(s["cost"]) if s["cost"] else 0
        per_day = "%d" % (0.05 / average) if average else "?"
        out.append("- %s = %s (reasoning %s): $%.6f a card, %s cards a day, "
                   "median %.1f s, %d failed" % (letter, model, effort, average, per_day,
                                                 median(s["time"]), s["failed"]))
    print("\nResults:", save("text", "\n".join(out) + "\n"))


if __name__ == "__main__":
    main()
