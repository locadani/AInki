"""Transcribes every recording listed in recordings.csv and checks whether the
German word is spelled right. Put the audio files in recordings/."""
import base64, csv
from common import HERE, key, post, median, save

# Speech models, each with no hint, an Italian hint and (if a word was typed) that word as a hint.
MODELS = ["openai/gpt-transcribe", "elevenlabs/scribe-v2", "google/gemini-3.5-transcribe"]
LISTENER = "google/gemini-3.5-flash-lite"  # hears the audio directly, told both languages
LISTEN = ("Write down exactly what is said, in the languages it is said in. The speaker is "
          "Italian and learning German: expect German words inside Italian speech. "
          "Reply with the transcript only.")


def variants(model, typed):
    found = [("no hint", {}), ("language it", {"language": "it"})]
    if typed:
        found.append(("typed word as hint", {"keyterms": [typed]}))
    if model.startswith("openai/"):
        # OpenRouter does not document whether this reaches OpenAI; compare with "no hint"
        found.append(("it+de (may be ignored)",
                      {"provider": {"options": {"openai": {"languages": ["it", "de"]}}}}))
    return found


def main():
    token = key()
    with open(HERE / "recordings.csv", newline="", encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f) if (HERE / "recordings" / r["file"]).is_file()]
    if not rows:
        raise SystemExit("No files from recordings.csv found in recordings/.")
    out, stats = ["# Speech test", ""], {}

    def record(name, row, text, error, seconds, cost):
        s = stats.setdefault(name, {"right": 0, "total": 0, "cost": [], "time": [], "failed": 0})
        if error:
            s["failed"] += 1
            out.append("- %s: FAILED %s" % (name, error))
            return
        right = row["word"].casefold() in text.casefold()
        s["right"] += right
        s["total"] += 1
        s["cost"].append(cost)
        s["time"].append(seconds)
        out.append("- %s %s: %s" % ("✅" if right else "❌", name, text.strip()))

    for row in rows:
        path = HERE / "recordings" / row["file"]
        audio = {"data": base64.b64encode(path.read_bytes()).decode(),
                 "format": path.suffix.lstrip(".").lower()}
        out += ["", "## %s — word: %s, typed: %s" % (row["file"], row["word"], row["typed"] or "-"), ""]
        for model in MODELS:
            for label, extra in variants(model, row["typed"]):
                reply, error, seconds = post("/audio/transcriptions",
                                             dict(model=model, input_audio=audio, **extra), token)
                usage = (reply or {}).get("usage", {})
                record("%s, %s" % (model, label), row, (reply or {}).get("text", ""),
                       error, seconds, usage.get("cost") or 0.0)
        reply, error, seconds = post("/chat/completions", {
            "model": LISTENER, "reasoning": {"effort": "minimal"}, "max_tokens": 500,
            "messages": [{"role": "user", "content": [
                {"type": "text", "text": LISTEN},
                {"type": "input_audio", "input_audio": audio}]}]}, token)
        text = "" if error else reply["choices"][0]["message"]["content"] or ""
        record(LISTENER + ", told both languages", row, text, error, seconds,
               ((reply or {}).get("usage", {}).get("cost")) or 0.0)
        print(row["file"], "done")

    out += ["", "## Summary (word spelled right)", ""]
    for name, s in sorted(stats.items(), key=lambda i: -i[1]["right"] / max(i[1]["total"], 1)):
        average = sum(s["cost"]) / len(s["cost"]) if s["cost"] else 0
        out.append("- %s: %d/%d, $%.6f a recording, median %.1f s, %d failed" % (
            name, s["right"], s["total"], average, median(s["time"]), s["failed"]))
    print("\nResults:", save("speech", "\n".join(out) + "\n"))


if __name__ == "__main__":
    main()
